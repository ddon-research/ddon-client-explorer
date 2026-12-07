//! The platform: the window's renderer and fonts, the pickers, the client folder's files, the
//! index cache's place, the audio device and the environment. Nothing below the composition root touches them.

use ddon_client_fs::{ClientDirs, ClientFolder, FsSource};
use ddon_gui::client::{CacheFile, Client};
use ddon_gui::sound::{Audio, Sound, Speaker};
use ddon_gui::state::{Opener, Translating};
use ddon_gui::ui::Request;
use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup};
use rodio::buffer::SamplesBuffer;
use std::num::NonZero;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The window: wgpu on Direct3D 12 on Windows, the system's fonts behind egui's own so a
/// message's Japanese text shows.
pub(crate) fn options() -> eframe::NativeOptions {
    let wgpu_setup = WgpuSetup::without_display_handle();
    #[cfg(windows)]
    let wgpu_setup = {
        let mut wgpu_setup = wgpu_setup;
        if let WgpuSetup::CreateNew(create_new) = &mut wgpu_setup {
            create_new.instance_descriptor.backends = eframe::egui_wgpu::wgpu::Backends::DX12;
        }
        wgpu_setup
    };
    eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: WgpuConfiguration {
            wgpu_setup,
            ..WgpuConfiguration::default()
        },
        system_font_fallback: true,
        ..eframe::NativeOptions::default()
    }
}

/// The client folder `DDON_CLIENT_DIR` names, opened at start; `None` without one.
pub(crate) fn client_from_env() -> Option<Client> {
    match ClientFolder::from_env() {
        ClientFolder::Available(dirs) => Some(folder(&dirs)),
        ClientFolder::Unavailable(_) => None,
    }
}

/// Picks what `request` asks for and opens it, the picker and the reads on a thread of
/// their own.
pub(crate) fn pick(request: Request, opener: Opener) {
    std::thread::spawn(move || {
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
        };
        if let Some(path) = picked {
            open(&path, &opener);
        }
    });
}

/// Opens the folder or archive dropped at `path`, on a thread of its own.
pub(crate) fn open_path(path: PathBuf, opener: Opener) {
    std::thread::spawn(move || open(&path, &opener));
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
        if let ClientFolder::Available(dirs) = resolved {
            opener.open(folder(&dirs));
        }
        return;
    }
    let name = path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    if let Ok(bytes) = std::fs::read(path) {
        opener.open(Client::archive(&name, bytes));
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
