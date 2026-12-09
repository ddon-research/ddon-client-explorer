//! The platform: the window's renderer and fonts, persisted settings, the pickers, the client
//! folder's files, the index cache's place, the audio device and the environment. Nothing below
//! the composition root touches them.

use ddon_client::container::Cipher;
use ddon_client_fs::{ClientDirs, ClientFolder, FsSource};
use ddon_gui::client::{CacheFile, Client};
use ddon_gui::edit::{BuiltArchivesBundle, EditKey, ModFolderBundle, ReplaceArchivePlan};
use ddon_gui::sound::{Audio, Sound, Speaker};
use ddon_gui::state::{Opener, Translating};
use ddon_gui::ui::Request;
use ddon_gui::ux::{CancelToken, JobQueue, Settings, WgpuBackend};
use eframe::egui;
use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup, wgpu};
use rodio::buffer::SamplesBuffer;
use std::num::NonZero;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The window: wgpu with the configured backend, geometry from `settings`, and the system's
/// fonts behind egui's own so Japanese text shows.
pub(crate) fn options(settings: &Settings) -> eframe::NativeOptions {
    let mut wgpu_setup = WgpuSetup::without_display_handle();
    if let WgpuSetup::CreateNew(create_new) = &mut wgpu_setup {
        create_new.instance_descriptor.backends = match settings.wgpu_backend {
            WgpuBackend::Auto => {
                #[cfg(windows)]
                {
                    wgpu::Backends::DX12 | wgpu::Backends::VULKAN
                }
                #[cfg(not(windows))]
                {
                    wgpu::Backends::PRIMARY
                }
            }
            WgpuBackend::Dx12 => wgpu::Backends::DX12,
            WgpuBackend::Vulkan => wgpu::Backends::VULKAN,
        };
    }
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([settings.window.width, settings.window.height]);
    if let (Some(x), Some(y)) = (settings.window.x, settings.window.y) {
        viewport = viewport.with_position([x, y]);
    }
    if settings.window.maximized {
        viewport = viewport.with_maximized(true);
    }
    eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: WgpuConfiguration {
            wgpu_setup,
            ..WgpuConfiguration::default()
        },
        system_font_fallback: true,
        ..eframe::NativeOptions::default()
    }
}

/// Loads persisted settings from the user's local application data, falling back to defaults.
pub(crate) fn load_settings() -> Settings {
    let Some(path) = settings_path() else {
        return Settings::default();
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Settings::default();
    };
    Settings::from_json(&text).unwrap_or_default()
}

/// Persists `settings` to the user's local application data.
pub(crate) fn save_settings(settings: &Settings) {
    let Some(path) = settings_path() else {
        return;
    };
    let Ok(json) = settings.to_json() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(&path, json);
}

fn settings_path() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .or_else(|| std::env::var_os("XDG_CACHE_HOME"))
        .map(PathBuf::from)?;
    Some(base.join("ddon-client-explorer").join("settings.json"))
}

/// The client folder `DDON_CLIENT_DIR` names, opened at start; `None` without one.
pub(crate) fn client_from_env() -> Option<Client> {
    match ClientFolder::from_env() {
        ClientFolder::Available(dirs) => Some(folder(&dirs)),
        ClientFolder::Unavailable(_) => None,
    }
}

/// Picks or opens what `request` asks for on the bounded picker or worker queue.
pub(crate) fn pick(request: Request, opener: Opener, queue: &JobQueue, picker: &JobQueue) {
    match request {
        Request::OpenPath(path) => {
            open_path(PathBuf::from(path), opener, queue);
        }
        Request::SaveMod(bundle) => save_mod_dialog(bundle, opener, picker),
        Request::BuildModdedArchives(bundle) => build_archives_dialog(bundle, opener, picker),
        Request::ReplaceInArchive(plan) => replace_archive_on_disk(plan, opener, queue),
        Request::ImportEditFile { key, class } => import_edit_dialog(key, class, opener, picker),
        Request::OpenFolder | Request::OpenArchive | Request::OpenTranslation => {
            picker.submit(
                CancelToken::new(),
                Box::new(move || {
                    let picked = match request {
                        Request::OpenFolder => rfd::FileDialog::new()
                            .set_title("Open a client folder")
                            .pick_folder(),
                        Request::OpenArchive => rfd::FileDialog::new()
                            .set_title("Open an archive")
                            .add_filter("Archive", &["arc"])
                            .pick_file(),
                        Request::OpenTranslation => {
                            if let Some(path) = rfd::FileDialog::new()
                                .set_title("Open a translation")
                                .add_filter("Translation CSV", &["csv"])
                                .pick_file()
                            {
                                translate(&path, &opener);
                            }
                            return;
                        }
                        _ => return,
                    };
                    if let Some(path) = picked {
                        open(&path, &opener);
                    }
                }),
            );
        }
    }
}

fn save_mod_dialog(bundle: ModFolderBundle, opener: Opener, picker: &JobQueue) {
    picker.submit(
        CancelToken::new(),
        Box::new(move || {
            let Some(folder) = rfd::FileDialog::new()
                .set_title("Save mod folder")
                .pick_folder()
            else {
                return;
            };
            let result = bundle
                .write_with(|rel, bytes| write_relative(&folder, rel, bytes))
                .map(|count| format!("Saved mod ({count} files) to {}", folder.display()));
            opener.edit_io(result);
        }),
    );
}

fn build_archives_dialog(bundle: BuiltArchivesBundle, opener: Opener, picker: &JobQueue) {
    picker.submit(
        CancelToken::new(),
        Box::new(move || {
            let Some(folder) = rfd::FileDialog::new()
                .set_title("Choose output folder for modded archives")
                .pick_folder()
            else {
                return;
            };
            let result = bundle
                .write_with(|rel, bytes| write_relative(&folder, rel, bytes))
                .map(|count| format!("Built {count} modded archive(s) into {}", folder.display()));
            opener.edit_io(result);
        }),
    );
}

fn replace_archive_on_disk(plan: ReplaceArchivePlan, opener: Opener, queue: &JobQueue) {
    queue.submit(
        CancelToken::new(),
        Box::new(move || {
            let archive = plan.archive.clone();
            let target = PathBuf::from(&plan.target_path);
            let backup = PathBuf::from(format!("{}.bak", plan.target_path));
            let result = Cipher::pc()
                .map_err(|error| error.to_string())
                .and_then(|cipher| {
                    plan.apply_with(
                        || std::fs::read(&target).map_err(|e| format!("{}: {e}", target.display())),
                        |orig| {
                            std::fs::write(&backup, orig)
                                .map_err(|e| format!("{}: {e}", backup.display()))
                        },
                        |patched| {
                            std::fs::write(&target, patched)
                                .map_err(|e| format!("{}: {e}", target.display()))
                        },
                        &cipher,
                    )
                });
            opener.replace_completed(archive, result);
        }),
    );
}

fn import_edit_dialog(key: EditKey, class: &'static str, opener: Opener, picker: &JobQueue) {
    picker.submit(
        CancelToken::new(),
        Box::new(move || {
            let Some(path) = rfd::FileDialog::new()
                .set_title("Import edited document or bytes")
                .add_filter("Documents", &["json", "yaml", "yml"])
                .pick_file()
            else {
                return;
            };
            let file_name = path
                .file_name()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
            match std::fs::read(&path) {
                Ok(bytes) => opener.imported_edit(key, class, file_name, bytes),
                Err(error) => opener.edit_io(Err(format!("{}: {error}", path.display()))),
            }
        }),
    );
}

fn write_relative(root: &Path, relative: &str, bytes: &[u8]) -> Result<(), String> {
    let dest = root.join(relative);
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    std::fs::write(&dest, bytes).map_err(|e| format!("{}: {e}", dest.display()))
}

/// Opens the folder or archive at `path` on the bounded worker queue.
pub(crate) fn open_path(path: PathBuf, opener: Opener, queue: &JobQueue) {
    queue.submit(CancelToken::new(), Box::new(move || open(&path, &opener)));
}

/// Loads the translation CSV at `path` on the bounded worker queue.
pub(crate) fn load_translation(path: PathBuf, opener: Opener, queue: &JobQueue) {
    queue.submit(
        CancelToken::new(),
        Box::new(move || translate(&path, &opener)),
    );
}

/// Names the window's messages with the translation CSV at `path`.
fn translate(path: &Path, opener: &Opener) {
    let name = path.display().to_string();
    let translating = match std::fs::read(path) {
        Ok(bytes) => Translating::read(&name, &bytes),
        Err(error) => Translating::Refused {
            name,
            why: error.to_string(),
        },
    };
    opener.translate(translating);
}

fn open(path: &Path, opener: &Opener) {
    if path.is_dir() {
        let resolved = ClientFolder::resolve(Some(path.as_os_str().to_owned()), Path::is_dir);
        match resolved {
            ClientFolder::Available(dirs) => opener.open(folder(&dirs)),
            ClientFolder::Unavailable(why) => {
                opener.fail(format!("{}: {why}", path.display()));
            }
        }
        return;
    }
    if !path.exists() {
        opener.fail(format!("{}: path does not exist", path.display()));
        return;
    }
    if path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| !ext.eq_ignore_ascii_case("arc"))
    {
        opener.fail(format!(
            "{}: expected a client folder or .arc archive",
            path.display()
        ));
        return;
    }
    let name = path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    match std::fs::read(path) {
        Ok(bytes) => opener.open(Client::archive(&name, bytes)),
        Err(error) => opener.fail(format!("{}: {error}", path.display())),
    }
}

/// The client folder `dirs`, its index cache under the user's local application data.
fn folder(dirs: &ClientDirs) -> Client {
    let version = dirs.version_list(|path| std::fs::read(path));
    let build = dirs
        .build(|path| std::fs::read(path), None)
        .unwrap_or(ddon_client::ClientBuild {
            platform: dirs.platform(),
            number: None,
        });
    let cache = cache_path(&dirs.rom).map(|path| {
        let read_path = path.clone();
        CacheFile {
            read: Box::new(move || std::fs::read(&read_path)),
            write: Box::new(move |bytes| {
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::write(&path, bytes)
            }),
        }
    });
    Client {
        name: dirs.install().display().to_string(),
        source: Arc::new(FsSource::client(dirs)),
        build,
        version,
        cache,
        rom: Some(dirs.rom.display().to_string()),
    }
}

/// The cache file of the folder `rom`: `ddon-client-explorer/index/<the folder's path, its
/// separators and colon as `_`>.idx` under the local application data.
fn cache_path(rom: &Path) -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("XDG_CACHE_HOME"))
        .map(PathBuf::from)?;
    let name: String = rom
        .to_string_lossy()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    Some(
        base.join("ddon-client-explorer")
            .join("index")
            .join(format!("{name}.idx")),
    )
}

/// The default audio device the sound tab plays through, or why there is none.
pub(crate) fn audio() -> Audio {
    match rodio::DeviceSinkBuilder::open_default_sink() {
        Ok(mut sink) => {
            sink.log_on_drop(false);
            Audio::Device(Box::new(DeviceSpeaker {
                sink,
                player: None,
                rate: 0,
            }))
        }
        Err(error) => Audio::Unavailable(error.to_string()),
    }
}

/// The audio device through rodio: each play a player of its own on the device's mixer, so
/// its position counts from the frame it started at.
struct DeviceSpeaker {
    sink: rodio::MixerDeviceSink,
    player: Option<rodio::Player>,
    /// The frames per second of what plays.
    rate: u32,
}

impl Speaker for DeviceSpeaker {
    fn play(&mut self, sound: &Sound, from: usize) -> Result<(), String> {
        let channels = NonZero::new(sound.pcm.channels).ok_or("a sound without channels")?;
        let rate = NonZero::new(sound.pcm.sample_rate).ok_or("a sound of no frames a second")?;
        let start = from.saturating_mul(usize::from(channels.get()));
        let samples: Vec<f32> = sound
            .pcm
            .samples
            .get(start..)
            .unwrap_or_default()
            .iter()
            .map(|sample| f32::from(*sample) / 32768.0)
            .collect();
        self.stop();
        let player = rodio::Player::connect_new(self.sink.mixer());
        player.append(SamplesBuffer::new(channels, rate, samples));
        self.rate = rate.get();
        self.player = Some(player);
        Ok(())
    }

    fn pause(&mut self) {
        if let Some(player) = &self.player {
            player.pause();
        }
    }

    fn resume(&mut self) {
        if let Some(player) = &self.player {
            player.play();
        }
    }

    fn stop(&mut self) {
        if let Some(player) = self.player.take() {
            player.stop();
        }
    }

    fn played(&self) -> usize {
        let Some(player) = &self.player else {
            return 0;
        };
        let frames = player.get_pos().as_micros() * u128::from(self.rate) / 1_000_000;
        usize::try_from(frames).unwrap_or(usize::MAX)
    }

    fn ended(&self) -> bool {
        self.player.as_ref().is_some_and(rodio::Player::empty)
    }
}
