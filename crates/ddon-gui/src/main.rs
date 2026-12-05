//! ddon-client-explorer-gui: the window over a client folder or one archive. The composition
//! root: it starts the window and hands the platform's work (pickers, files, the cache's
//! place, the environment) to [`platform`].

#![windows_subsystem = "windows"]

mod platform;

use ddon_gui::state::{Job, Opening, Repaint, Spawn};
use ddon_gui::ui::Explorer;
use eframe::egui;
use std::sync::Arc;
use std::time::Instant;

fn main() -> eframe::Result {
    let spawn: Spawn = Arc::new(|job: Job| {
        std::thread::spawn(job);
    });
    let repaint: Repaint = Arc::new(|| {});
    eframe::run_native(
        "ddon-client-explorer",
        platform::options(),
        Box::new(move |creation| {
            let mut explorer = Explorer::new(spawn, repaint)?;
            explorer.attach_device(creation.wgpu_render_state.as_ref());
            explorer.state.set_audio(platform::audio());
            let context = creation.egui_ctx.clone();
            explorer
                .state
                .set_repaint(Arc::new(move || context.request_repaint()));
            if let Some(client) = platform::client_from_env() {
                explorer.state.open(client);
            }
            Ok(Box::new(App {
                explorer,
                started: Instant::now(),
                shown: Shown::Nothing,
            }))
        }),
    )
}

/// The window, with the platform's answers to what it asks.
struct App {
    explorer: Explorer,
    /// When the window was asked for.
    started: Instant,
    /// How far the start is shown, each step written once to the standard error.
    shown: Shown,
}

/// How far the start is shown.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shown {
    /// No frame yet.
    Nothing,
    /// The first frame, the tree not yet.
    FirstFrame,
    /// The tree of the client opened at start.
    Tree,
}

impl App {
    /// Writes the time to the first frame, then to the first frame that shows the tree, to
    /// the standard error (the measure of the release build's start).
    fn note_start(&mut self) {
        let state = &self.explorer.state;
        let next = match self.shown {
            Shown::Nothing => Shown::FirstFrame,
            Shown::FirstFrame
                if matches!(state.opening, Opening::Open(_)) && !state.rows.is_empty() =>
            {
                Shown::Tree
            }
            Shown::FirstFrame | Shown::Tree => return,
        };
        let elapsed = self.started.elapsed().as_millis();
        match next {
            Shown::FirstFrame => eprintln!("first frame: {elapsed} ms"),
            Shown::Nothing | Shown::Tree => {
                let cache = state
                    .cache
                    .as_ref()
                    .map_or_else(String::new, ToString::to_string);
                eprintln!(
                    "tree shown: {elapsed} ms ({} records; {cache})",
                    state.tree.entries.len()
                );
            }
        }
        self.shown = next;
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.explorer.ui(ui);
        self.note_start();
        let dropped = ui.input(|input| input.raw.dropped_files.clone());
        let opener = self.explorer.state.opener();
        for file in dropped {
            platform::open_path(file.path().to_path_buf(), opener.clone());
        }
        if let Some(request) = self.explorer.take_request() {
            platform::pick(request, opener);
        }
    }
}
