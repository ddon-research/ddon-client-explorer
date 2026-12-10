//! 3D viewport keyboard/mouse steering and camera shortcut helpers.

use crate::model3d::Orbit;
use crate::orbit::AxisView;
use crate::steer::{Alt, Button, Drag, FlyKey, FlyMode, Keyboard, Pace, Reset, Steer};
use ddon_render::glam::Vec2;
use eframe::egui::{self, Key, PointerButton, Ui};

/// The 3D view's controls, its tooltip.
pub const CONTROLS: &str = "Left drag: orbit around target\n\
Right drag: look around in place (fly mode)\n\
Middle drag, Shift+middle drag or Alt+left drag: pan\n\
Wheel: zoom toward the cursor (or adjust fly speed while holding right button)\n\
W A S D: fly forward, left, back, right; Q E: down, up \
(after a click on the view, or with the right button held)\n\
Shift: fly faster; Ctrl: fly slower\n\
1 / 3 / 7 (Ctrl+ for opposite): Front / Right / Top view; 5: toggle Orthographic\n\
Double-click or F: frame all; Shift+F: frame selection";

pub(super) fn ndc_at(pos: egui::Pos2, rect: egui::Rect) -> Vec2 {
    let local = (pos - rect.min) / rect.size();
    Vec2::new(local.x * 2.0 - 1.0, 1.0 - local.y * 2.0)
}

/// Applies keyboard view-preset (`1`, `3`, `7`, with `Ctrl` for opposite) and projection (`5`)
/// shortcuts when the 3D view is focused; returns `true` when camera orientation changed.
pub(super) fn apply_view_shortcuts(ui: &Ui, focused: bool, orbit: &mut Orbit) -> bool {
    if !focused {
        return false;
    }
    let (preset, toggle) = ui.input(|i| {
        if i.modifiers.alt || i.modifiers.shift {
            return (None, false);
        }
        let ctrl = i.modifiers.ctrl || i.modifiers.command;
        let preset = [
            (Key::Num1, AxisView::Front, AxisView::Back),
            (Key::Num3, AxisView::Right, AxisView::Left),
            (Key::Num7, AxisView::Top, AxisView::Bottom),
        ]
        .into_iter()
        .find_map(|(k, a, b)| i.key_pressed(k).then_some(if ctrl { b } else { a }));
        (preset, !ctrl && i.key_pressed(Key::Num5))
    });
    if toggle {
        orbit.toggle_projection();
    }
    preset.is_some_and(|view| {
        orbit.set_axis_view(view);
        true
    })
}

pub(super) fn pick_flag<T>(cond: bool, yes: T, no: T) -> T {
    if cond { yes } else { no }
}

/// The frame's input over the view at `rect`.
pub(super) fn steer_of(ui: &Ui, response: &egui::Response, rect: egui::Rect) -> Steer {
    let drag = [
        (PointerButton::Primary, Button::Primary),
        (PointerButton::Secondary, Button::Secondary),
        (PointerButton::Middle, Button::Middle),
    ]
    .into_iter()
    .find(|&(pointer, _)| response.dragged_by(pointer))
    .map(|(_, button)| Drag {
        button,
        alt: pick_flag(ui.input(|i| i.modifiers.alt), Alt::Held, Alt::Up),
        delta: Vec2::new(response.drag_delta().x, response.drag_delta().y),
    });
    let cursor = response
        .hover_pos()
        .filter(|_| rect.is_positive())
        .map(|at| ndc_at(at, rect));
    let focused = response.has_focus();
    let rmb_held = response.dragged_by(PointerButton::Secondary)
        || (response.is_pointer_button_down_on()
            && ui.input(|input| input.pointer.secondary_down()));
    let listening = focused || rmb_held;
    let hovered = response.hovered();
    let double_clicked = response.double_clicked();
    ui.input(|input| {
        let reset =
            double_clicked || (focused && input.key_pressed(Key::F) && !input.modifiers.shift);
        let pace = if input.modifiers.shift {
            Pace::Fast
        } else if input.modifiers.ctrl {
            Pace::Slow
        } else {
            Pace::Normal
        };
        Steer {
            drag,
            wheel: pick_flag(hovered || rmb_held, input.smooth_scroll_delta.y, 0.0),
            cursor,
            keys: FlyKey::ALL
                .into_iter()
                .filter(|&k| input.key_down(key_of(k)))
                .collect(),
            keyboard: pick_flag(listening, Keyboard::Listening, Keyboard::Ignored),
            fly_mode: pick_flag(rmb_held, FlyMode::Active, FlyMode::Inactive),
            pace,
            seconds: input.stable_dt,
            size: Vec2::new(rect.width(), rect.height()),
            reset: pick_flag(reset, Reset::Asked, Reset::No),
        }
    })
}

const fn key_of(key: FlyKey) -> Key {
    match key {
        FlyKey::Forward => Key::W,
        FlyKey::Back => Key::S,
        FlyKey::Left => Key::A,
        FlyKey::Right => Key::D,
        FlyKey::Down => Key::Q,
        FlyKey::Up => Key::E,
    }
}
