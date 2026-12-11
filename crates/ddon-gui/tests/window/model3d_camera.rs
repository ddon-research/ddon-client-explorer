//! 3D camera presets, projection toggles, and preference persistence in the window.

use super::model3d::{button, shown_in_3d, window};
use ddon_gui::model3d::Orbit;
use ddon_render::Projection;
use eframe::egui::accesskit::Role;
use eframe::egui::{Key, Modifiers, PointerButton};
use egui_kittest::kittest::Queryable;

#[test]
fn camera_presets_orthographic_and_preferences_persist_without_blocking_alt_history() {
    let mut harness = window();
    shown_in_3d(&mut harness, "obj/m02/m02.mod");
    assert!(harness.query_all_by_label("FOV").next().is_some());
    harness.get_by_label("Orthographic").click();
    harness.run();
    assert!(harness.query_all_by_label("FOV").next().is_none());
    harness.get_by_label("Invert Y").click();
    harness.get_by_label("Top").click();
    harness.run();
    let top = harness.state().state.orbit.expect("orbit");
    assert_eq!(top.projection, Projection::Orthographic);
    assert!(top.invert_y);
    assert!((top.pitch - Orbit::MAX_PITCH).abs() < 1.0e-5);

    // Focus canvas and test keyboard presets (1/3/7, Ctrl+1, 5).
    let centre = harness
        .get_by_role_and_label(Role::Image, "3D view")
        .rect()
        .center();
    harness.hover_at(centre);
    harness.event(button(centre, PointerButton::Primary, true));
    harness.event(button(centre, PointerButton::Primary, false));
    harness.run();
    harness.key_press(Key::Num1);
    harness.run();
    assert!(harness.state().state.orbit.expect("orbit").pitch.abs() < 1.0e-5);
    harness.key_press(Key::Num5);
    harness.run();
    assert_eq!(
        harness.state().state.orbit.expect("orbit").projection,
        Projection::Perspective
    );

    // Preferences persist when switching to another mesh.
    shown_in_3d(&mut harness, "stage/st02/st02_h00.sbc");
    assert!(harness.state().state.orbit.expect("orbit").invert_y);

    // Alt+ArrowLeft navigates selection history rather than being swallowed by 3D view.
    harness.key_combination_modifiers(Modifiers::ALT, &[Key::ArrowLeft]);
    harness.run();
    let selected = harness
        .state()
        .state
        .selected
        .as_ref()
        .map(|s| s.entry.slashed());
    assert_eq!(selected.as_deref(), Some("obj/m02/m02.mod"));
}
