//! Styled error and warning banners with a Copy error action, plus byte-size formatting for
//! the status bar.

use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, Ui};

/// How severe a banner is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// A refusal or failure.
    Error,
    /// A non-fatal warning or unavailable optional subsystem.
    Warning,
}

/// Draws styled error and warning banners with a Copy error button.
pub struct ErrorBanner;

impl ErrorBanner {
    /// Draws a banner with `message` and a Copy error button.
    pub fn show(ui: &mut Ui, severity: Severity, message: &str) {
        let (fill, border, text_color) = palette(ui.visuals().dark_mode, severity);
        egui::Frame::NONE
            .fill(fill)
            .stroke(Stroke::new(1.0, border))
            .corner_radius(CornerRadius::same(4))
            .inner_margin(Margin::symmetric(8, 4))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(message).color(text_color));
                    if ui.small_button("Copy error").clicked() {
                        ui.ctx().copy_text(message.to_owned());
                    }
                });
            });
    }

    /// Draws a dismissible banner; returns `true` when the user clicks Dismiss.
    pub fn show_dismissible(ui: &mut Ui, severity: Severity, message: &str) -> bool {
        let (fill, border, text_color) = palette(ui.visuals().dark_mode, severity);
        let mut dismissed = false;
        egui::Frame::NONE
            .fill(fill)
            .stroke(Stroke::new(1.0, border))
            .corner_radius(CornerRadius::same(4))
            .inner_margin(Margin::symmetric(8, 4))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(message).color(text_color));
                    if ui.small_button("Copy error").clicked() {
                        ui.ctx().copy_text(message.to_owned());
                    }
                    if ui.small_button("Dismiss").clicked() {
                        dismissed = true;
                    }
                });
            });
        dismissed
    }
}

const fn palette(dark_mode: bool, severity: Severity) -> (Color32, Color32, Color32) {
    match (dark_mode, severity) {
        (true, Severity::Error) => (
            Color32::from_rgb(68, 24, 24),
            Color32::from_rgb(190, 72, 72),
            Color32::from_rgb(255, 204, 204),
        ),
        (false, Severity::Error) => (
            Color32::from_rgb(254, 232, 232),
            Color32::from_rgb(192, 54, 54),
            Color32::from_rgb(128, 20, 20),
        ),
        (true, Severity::Warning) => (
            Color32::from_rgb(68, 52, 18),
            Color32::from_rgb(200, 152, 48),
            Color32::from_rgb(255, 230, 168),
        ),
        (false, Severity::Warning) => (
            Color32::from_rgb(255, 246, 214),
            Color32::from_rgb(186, 132, 24),
            Color32::from_rgb(112, 74, 8),
        ),
    }
}

/// Formats a byte count compactly for the status bar (`420 B`, `12.4 KiB`, `3.2 MiB`).
pub fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "displaying a file size to one decimal place tolerates f64 precision"
    )]
    let value = bytes as f64;
    if value < MIB {
        format!("{:.1} KiB", value / KIB)
    } else if value < GIB {
        format!("{:.1} MiB", value / MIB)
    } else {
        format!("{:.2} GiB", value / GIB)
    }
}
