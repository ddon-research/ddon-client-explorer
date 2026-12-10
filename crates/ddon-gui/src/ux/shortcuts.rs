//! Keyboard shortcuts cheat sheet window.

use eframe::egui::{self, ScrollArea, Ui};

/// One entry in the keyboard shortcuts reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShortcutEntry {
    /// Section heading.
    pub group: &'static str,
    /// Key combination label.
    pub keys: &'static str,
    /// What the shortcut does.
    pub description: &'static str,
}

/// The keyboard shortcuts cheat sheet.
pub struct ShortcutsHelp;

impl ShortcutsHelp {
    /// All documented shortcuts in display order.
    pub const ENTRIES: &'static [ShortcutEntry] = &[
        ShortcutEntry {
            group: "General",
            keys: "Ctrl+Shift+P",
            description: "Toggle command palette",
        },
        ShortcutEntry {
            group: "General",
            keys: "Ctrl+O",
            description: "Open client folder",
        },
        ShortcutEntry {
            group: "General",
            keys: "Ctrl+Shift+O",
            description: "Open archive",
        },
        ShortcutEntry {
            group: "General",
            keys: "F5",
            description: "Rescan client folder",
        },
        ShortcutEntry {
            group: "General",
            keys: "Ctrl+F",
            description: "Focus tree search",
        },
        ShortcutEntry {
            group: "General",
            keys: "Ctrl+Shift+C",
            description: "Copy selected file text",
        },
        ShortcutEntry {
            group: "General",
            keys: "Escape",
            description: "Close modal or clear tree filters",
        },
        ShortcutEntry {
            group: "Navigation",
            keys: "Alt+Left / Alt+Right",
            description: "Previous / next selected record",
        },
        ShortcutEntry {
            group: "Navigation",
            keys: "Alt+1 .. Alt+9",
            description: "Switch to pane",
        },
        ShortcutEntry {
            group: "Navigation",
            keys: "Alt+T / Alt+I / Alt+C",
            description: "Switch to Table, Inspector, or Changes pane",
        },
        ShortcutEntry {
            group: "Editing",
            keys: "Ctrl+Z",
            description: "Undo staged edit",
        },
        ShortcutEntry {
            group: "Editing",
            keys: "Ctrl+Y / Ctrl+Shift+Z",
            description: "Redo staged edit",
        },
        ShortcutEntry {
            group: "Editing",
            keys: "Ctrl+S",
            description: "Apply draft edit or save mod",
        },
        ShortcutEntry {
            group: "Tree",
            keys: "Up / Down",
            description: "Move tree cursor",
        },
        ShortcutEntry {
            group: "Tree",
            keys: "Right / Left",
            description: "Expand / collapse folder or jump to parent",
        },
        ShortcutEntry {
            group: "Tree",
            keys: "Enter",
            description: "Toggle folder or select record",
        },
        ShortcutEntry {
            group: "Media & 3D",
            keys: "Space",
            description: "Play or pause in Sound or 2D Screen",
        },
        ShortcutEntry {
            group: "Media & 3D",
            keys: "W A S D / Q E / F",
            description: "Fly camera and frame all in 3D view",
        },
    ];

    /// Draws the cheat sheet window while `*open` is true.
    pub fn show(ctx: &egui::Context, open: &mut bool) {
        if !*open {
            return;
        }
        let mut keep_open = *open;
        egui::Window::new("Keyboard shortcuts")
            .collapsible(false)
            .open(&mut keep_open)
            .show(ctx, |ui| {
                ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    grid(ui);
                });
                ui.separator();
                if ui.button("Close").clicked() {
                    *open = false;
                }
            });
        *open &= keep_open;
    }
}

fn grid(ui: &mut Ui) {
    egui::Grid::new("shortcuts_help")
        .striped(true)
        .num_columns(3)
        .show(ui, |ui| {
            ui.strong("Group");
            ui.strong("Shortcut");
            ui.strong("Action");
            ui.end_row();
            for entry in ShortcutsHelp::ENTRIES {
                ui.label(entry.group);
                ui.monospace(entry.keys);
                ui.label(entry.description);
                ui.end_row();
            }
        });
}
