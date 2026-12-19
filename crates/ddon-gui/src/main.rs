//! ddon-client-explorer-gui: the window over a client folder or one archive. The composition
//! root: it starts the window and hands the platform's work (pickers, files, settings, the
//! cache's place, the environment) to [`platform`].

#![windows_subsystem = "windows"]

mod platform;

use ddon_gui::state::{Opening, Repaint};
use ddon_gui::ui::Explorer;
use ddon_gui::ux::{JobQueue, WindowGeometry};
use eframe::egui;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

/// Interactive search debounce delay in seconds for the live window.
const LIVE_SEARCH_DEBOUNCE_SECS: f64 = 0.15;

#[cfg(feature = "dhat-heap")]
#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

fn main() -> eframe::Result {
    #[cfg(feature = "dhat-heap")]
    let _profiler = {
        let path = std::env::var_os("DHAT_OUT")
            .filter(|value| !value.is_empty())
            .map_or_else(|| PathBuf::from("dhat-heap.json"), PathBuf::from);
        dhat::Profiler::builder().file_name(path).build()
    };
    let settings = platform::load_settings();
    let options = platform::options(&settings);
    let initial_window = settings.window.clone();
    let last_translation = settings.last_translation.clone();
    eframe::run_native(
        "ddon-client-explorer",
        options,
        Box::new(move |creation| {
            let queue = JobQueue::interactive();
            let picker = JobQueue::new(1, 8);
            let repaint: Repaint = Arc::new(|| {});
            let mut explorer = Explorer::with_settings(queue.spawn(), repaint, settings)?;
            explorer.set_search_debounce(LIVE_SEARCH_DEBOUNCE_SECS);
            explorer.attach_device(creation.wgpu_render_state.as_ref());
            explorer.state.set_audio(platform::audio());
            let context = creation.egui_ctx.clone();
            explorer
                .state
                .set_repaint(Arc::new(move || context.request_repaint()));
            if let Some(path) = last_translation {
                let candidate = PathBuf::from(&path);
                if candidate.is_file() {
                    platform::load_translation(candidate, explorer.state.opener(), &queue);
                }
            }
            if let Some(client) = platform::client_from_env() {
                explorer.state.open(client);
            }
            Ok(Box::new(App {
                explorer,
                queue,
                picker,
                window: initial_window,
                started: Instant::now(),
                shown: Shown::Nothing,
            }))
        }),
    )
}

/// The window, with the platform's answers to what it asks.
struct App {
    explorer: Explorer,
    queue: JobQueue,
    picker: JobQueue,
    window: WindowGeometry,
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

    fn capture_geometry(&mut self, ctx: &egui::Context) {
        ctx.input(|input| {
            let viewport = input.viewport();
            if let Some(maximized) = viewport.maximized {
                self.window.maximized = maximized;
            }
            if !self.window.maximized {
                if let Some(rect) = viewport.inner_rect {
                    self.window.width = rect.width();
                    self.window.height = rect.height();
                }
                if let Some(rect) = viewport.outer_rect {
                    self.window.x = Some(rect.min.x);
                    self.window.y = Some(rect.min.y);
                }
            }
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.explorer.ui(ui);
        self.note_start();
        self.capture_geometry(ui.ctx());
        let dropped = ui.input(|input| input.raw.dropped_files.clone());
        let opener = self.explorer.state.opener();
        for file in dropped {
            platform::open_path(file.path().to_path_buf(), opener.clone(), &self.queue);
        }
        if let Some(request) = self.explorer.take_request() {
            platform::pick(request, opener, &self.queue, &self.picker);
        }
    }

    fn on_exit(&mut self) {
        let settings = self.explorer.snapshot_settings(Some(self.window.clone()));
        platform::save_settings(&settings);
    }
}
