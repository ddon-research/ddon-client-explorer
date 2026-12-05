//! ddon-client-explorer-gui: the window over a client folder or one archive. The composition
//! root: it starts the window and hands the platform's work (pickers, files, the cache's
//! place, the environment) to [`platform`].

#![windows_subsystem = "windows"]

mod platform;

use ddon_gui::state::{Job, Repaint, Spawn};
use ddon_gui::ui::Explorer;
use eframe::egui;
use std::sync::Arc;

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
            let context = creation.egui_ctx.clone();
            explorer
                .state
                .set_repaint(Arc::new(move || context.request_repaint()));
            if let Some(client) = platform::client_from_env() {
                explorer.state.open(client);
            }
            Ok(Box::new(App { explorer }))
        }),
    )
}

/// The window, with the platform's answers to what it asks.
struct App {
    explorer: Explorer,
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.explorer.ui(ui);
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
