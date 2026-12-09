//! The platform: the window's renderer and fonts, persisted settings, the pickers, the client
//! folder's files, the index cache's place, the audio device and the environment. Nothing below
//! the composition root touches them.

use ddon_client::container::Cipher;
use ddon_client_fs::{ClientDirs, ClientFolder, FsSource};
use ddon_gui::client::{CacheFile, Client};
use ddon_gui::edit::{
    BuiltArchivesBundle, EditKey, ModFolderBundle, ReplaceArchivePlan, ReplaceOutcome,
};
use ddon_gui::export_io::{self, ExportPayload, ImportRequest};
use ddon_gui::sound::{Audio, Sound, Speaker};
use ddon_gui::state::{Opener, Translating};
use ddon_gui::ui::Request;
use ddon_gui::ux::{CancelToken, JobQueue, Settings, WgpuBackend};
use eframe::egui;
use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup, wgpu};
use rodio::buffer::SamplesBuffer;
use std::io::Write as _;
use std::num::NonZero;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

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
        let base_descriptor = Arc::clone(&create_new.device_descriptor);
        create_new.device_descriptor = Arc::new(move |adapter| {
            let mut desc = base_descriptor(adapter);
            desc.required_features |= adapter.features() & wgpu::Features::TEXTURE_COMPRESSION_BC;
            desc
        });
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
        Request::Export(payload) => export_dialog(payload, opener, queue, picker),
        Request::Import(import) => import_media_dialog(import, opener, picker),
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
            let result = replace_archive_plan_on_disk(&plan);
            opener.replace_completed(archive, result);
        }),
    );
}

pub(crate) fn replace_archive_plan_on_disk(
    plan: &ReplaceArchivePlan,
) -> Result<ReplaceOutcome, String> {
    let target = PathBuf::from(&plan.target_path);
    let backup = PathBuf::from(format!("{}.bak", plan.target_path));
    let cipher = Cipher::pc().map_err(|error| error.to_string())?;
    plan.apply_with(
        || std::fs::read(&target).map_err(|e| format!("{}: {e}", target.display())),
        |orig| write_backup_if_absent(&backup, orig),
        |patched| write_atomic(&target, patched),
        &cipher,
    )
}

fn write_backup_if_absent(backup: &Path, orig: &[u8]) -> Result<(), String> {
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(backup)
    {
        Ok(mut file) => {
            if let Err(error) = file.write_all(orig).and_then(|()| file.flush()) {
                drop(file);
                let _ = std::fs::remove_file(backup);
                return Err(format!("{}: {error}", backup.display()));
            }
            Ok(())
        }
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(format!("{}: {error}", backup.display())),
    }
}

fn write_atomic(target: &Path, bytes: &[u8]) -> Result<(), String> {
    static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(0);

    let parent = target
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("archive");
    let pid = std::process::id();

    let (temp_path, mut file) = (0..64)
        .find_map(|_| {
            let seq = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
            let candidate = parent.join(format!(".{file_name}.tmp.{pid}.{seq}"));
            match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&candidate)
            {
                Ok(file) => Some(Ok((candidate, file))),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => None,
                Err(error) => Some(Err(format!("{}: {error}", candidate.display()))),
            }
        })
        .ok_or_else(|| format!("{}: failed to allocate temporary file", target.display()))??;

    if let Err(error) = file.write_all(bytes).and_then(|()| file.flush()) {
        drop(file);
        let _ = std::fs::remove_file(&temp_path);
        return Err(format!("{}: {error}", temp_path.display()));
    }
    drop(file);

    if let Err(error) = std::fs::rename(&temp_path, target) {
        let _ = std::fs::remove_file(&temp_path);
        return Err(format!("{}: {error}", target.display()));
    }
    Ok(())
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

fn safe_relative_path(relative: &str) -> Result<PathBuf, String> {
    if relative.starts_with(['/', '\\'])
        || Path::new(relative).components().any(|component| {
            matches!(
                component,
                Component::Prefix(_) | Component::RootDir | Component::ParentDir
            )
        })
        || relative
            .split(['\\', '/'])
            .any(|part| part == ".." || part.contains(':'))
    {
        return Err(format!("refusing escaping relative path `{relative}`"));
    }
    ddon_client_fs::relative_path(relative).map_err(|error| error.to_string())
}

pub(crate) fn write_relative(root: &Path, relative: &str, bytes: &[u8]) -> Result<(), String> {
    let clean = safe_relative_path(relative)?;
    let dest = root.join(clean);
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    std::fs::write(&dest, bytes).map_err(|e| format!("{}: {e}", dest.display()))
}

fn export_dialog(payload: ExportPayload, opener: Opener, queue: &JobQueue, picker: &JobQueue) {
    match payload {
        ExportPayload::SingleFile {
            title,
            default_name,
            filter_name,
            extensions,
            bytes,
            sidecars,
        } => {
            picker.submit(
                CancelToken::new(),
                Box::new(move || {
                    let mut dialog = rfd::FileDialog::new()
                        .set_title(&title)
                        .set_file_name(&default_name);
                    if !extensions.is_empty() {
                        let exts: Vec<&str> = extensions.iter().map(String::as_str).collect();
                        dialog = dialog.add_filter(&filter_name, &exts);
                    }
                    let Some(path) = dialog.save_file() else {
                        return;
                    };
                    let result = write_single_export(&path, &bytes, &sidecars);
                    opener.edit_io(result);
                }),
            );
        }
        ExportPayload::Folder { title, files } => {
            export_folder_dialog(title, files, opener, picker);
        }
        ExportPayload::Screenshot3d {
            title,
            default_name,
            scene,
            shot,
            width,
            height,
        } => {
            let render_queue = queue.spawn();
            picker.submit(
                CancelToken::new(),
                Box::new(move || {
                    let Some(path) = rfd::FileDialog::new()
                        .set_title(&title)
                        .set_file_name(&default_name)
                        .add_filter("PNG Image (*.png)", &["png"])
                        .save_file()
                    else {
                        return;
                    };
                    render_queue(Box::new(move || {
                        let result = export_io::render_screenshot_png(&scene, &shot, width, height)
                            .and_then(|png| {
                                std::fs::write(&path, &png)
                                    .map_err(|e| format!("{}: {e}", path.display()))
                                    .map(|()| format!("Saved 3D screenshot to {}", path.display()))
                            });
                        opener.edit_io(result);
                    }));
                }),
            );
        }
    }
}

fn export_folder_dialog(
    title: String,
    files: std::collections::BTreeMap<String, Vec<u8>>,
    opener: Opener,
    picker: &JobQueue,
) {
    picker.submit(
        CancelToken::new(),
        Box::new(move || {
            let Some(folder) = rfd::FileDialog::new().set_title(&title).pick_folder() else {
                return;
            };
            let mut written = 0usize;
            for (rel, bytes) in &files {
                if let Err(why) = write_relative(&folder, rel, bytes) {
                    opener.edit_io(Err(why));
                    return;
                }
                written += 1;
            }
            opener.edit_io(Ok(format!(
                "Exported {written} file(s) to {}",
                folder.display()
            )));
        }),
    );
}

fn write_single_export(
    path: &Path,
    bytes: &[u8],
    sidecars: &std::collections::BTreeMap<String, Vec<u8>>,
) -> Result<String, String> {
    std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    if let Some(parent) = path.parent() {
        for (name, sidecar_bytes) in sidecars {
            write_relative(parent, name, sidecar_bytes)?;
        }
    }
    let extra = if sidecars.is_empty() {
        String::new()
    } else {
        format!(" (+ {} sidecar)", sidecars.len())
    };
    Ok(format!("Exported {}{extra}", path.display()))
}

fn import_media_dialog(request: ImportRequest, opener: Opener, picker: &JobQueue) {
    picker.submit(
        CancelToken::new(),
        Box::new(move || match request {
            ImportRequest::Texture {
                key,
                layout,
                original,
            } => {
                let Some(path) = rfd::FileDialog::new()
                    .set_title("Import PNG or DDS Texture")
                    .add_filter("Texture Images", &["png", "dds"])
                    .pick_file()
                else {
                    return;
                };
                let name = file_name_of(&path);
                let result = std::fs::read(&path)
                    .map_err(|e| format!("{}: {e}", path.display()))
                    .and_then(|bytes| {
                        export_io::import_texture_bytes(key, layout, &original, &name, &bytes)
                    });
                deliver_staged(result.map(|s| vec![s]), &opener);
            }
            ImportRequest::Font(ctx) => {
                let Some(path) = rfd::FileDialog::new()
                    .set_title("Import BMFont Descriptor")
                    .add_filter("BMFont Descriptor", &["fnt", "xml"])
                    .pick_file()
                else {
                    return;
                };
                let result = read_and_import_font(&ctx, &path);
                deliver_staged(result, &opener);
            }
            ImportRequest::Model {
                key,
                layout,
                effect,
            } => {
                let Some(path) = rfd::FileDialog::new()
                    .set_title("Import glTF / GLB Model")
                    .add_filter("glTF Model", &["gltf", "glb"])
                    .pick_file()
                else {
                    return;
                };
                let result = read_and_import_model(key, layout, &effect, &path);
                deliver_staged(result.map(|s| vec![s]), &opener);
            }
            ImportRequest::Sound {
                key,
                class,
                layout,
                original,
            } => {
                let exts: &[&str] = if class == "rSoundSourceOggVorbis" {
                    &["ogg", "wav", "flac"]
                } else {
                    &["wav", "flac"]
                };
                let Some(path) = rfd::FileDialog::new()
                    .set_title("Import Audio File")
                    .add_filter("Audio", exts)
                    .pick_file()
                else {
                    return;
                };
                let name = file_name_of(&path);
                let result = std::fs::read(&path)
                    .map_err(|e| format!("{}: {e}", path.display()))
                    .and_then(|bytes| {
                        export_io::import_sound_bytes(key, class, layout, &original, &name, &bytes)
                    });
                deliver_staged(result.map(|s| vec![s]), &opener);
            }
        }),
    );
}

fn read_and_import_font(
    ctx: &export_io::FontImportContext,
    descriptor_path: &Path,
) -> Result<Vec<export_io::StagedImport>, String> {
    let dir = descriptor_path
        .parent()
        .ok_or_else(|| "descriptor has no parent folder".to_owned())?;
    let stem = descriptor_path
        .file_stem()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    let sidecar_path = dir.join(format!("{stem}.ddon.json"));
    let descriptor = std::fs::read(descriptor_path)
        .map_err(|e| format!("{}: {e}", descriptor_path.display()))?;
    let sidecar = std::fs::read(&sidecar_path)
        .map_err(|e| format!("missing sidecar {}: {e}", sidecar_path.display()))?;
    let png_reader = |name: &str| {
        let p = dir.join(name);
        std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))
    };
    export_io::import_font_files(ctx, &descriptor, &sidecar, &png_reader)
}

fn read_and_import_model(
    key: EditKey,
    layout: ddon_client::Layout,
    effect: &ddon_client::shader::Effect,
    model_path: &Path,
) -> Result<export_io::StagedImport, String> {
    let dir = model_path
        .parent()
        .ok_or_else(|| "model has no parent folder".to_owned())?;
    let stem = model_path
        .file_stem()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    let sidecar_path = dir.join(format!("{stem}.ddon.json"));
    let document =
        std::fs::read(model_path).map_err(|e| format!("{}: {e}", model_path.display()))?;
    let sidecar = std::fs::read(&sidecar_path)
        .map_err(|e| format!("missing sidecar {}: {e}", sidecar_path.display()))?;
    let name = file_name_of(model_path);
    let buffer_reader = |uri: &str| {
        let p = dir.join(uri);
        std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))
    };
    export_io::import_model_files(
        key,
        layout,
        effect,
        &name,
        &document,
        &sidecar,
        &buffer_reader,
    )
}

fn deliver_staged(result: Result<Vec<export_io::StagedImport>, String>, opener: &Opener) {
    match result {
        Ok(items) => {
            for item in items {
                opener.imported_edit(item.key, item.class, item.label, item.bytes);
            }
        }
        Err(why) => opener.edit_io(Err(why)),
    }
}

fn file_name_of(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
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
