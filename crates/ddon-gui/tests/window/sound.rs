//! The sound tab: a wave's, a stream's and a bank's waves decoded through the library, listed
//! with their rate, channels and length; the player's play, pause, stop and seek over a fake
//! speaker; a refusal and a missing audio device shown with their reasons; and the tab driven
//! by its labels.

use crate::common::{BUILD, at_once, client_of, no_repaint};
use ddon_client::BuildNumber;
use ddon_client_fs::VersionList;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::ArchiveEntry;
use ddon_export::sound::Pcm;
use ddon_gui::sound::{self, Audio, Clip, Sound, Speaker, Status};
use ddon_gui::state::{Asked, State};
use ddon_gui::ui::Explorer;
use eframe::egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rstest::rstest;
use std::sync::{Arc, Mutex};

/// A wave's class's type id.
fn wave_id() -> u32 {
    ddon_client::dti::type_id_of_class("rSoundSourceMSADPCM").expect("the wave class has an id")
}

/// A RIFF WAVE file of 16-bit PCM: `channels` channels at 8,000 Hz, `samples` interleaved;
/// `tag` in place of PCM's format tag where given.
fn wave_file(channels: u16, samples: &[i16], tag: u16) -> Vec<u8> {
    let mut format = Vec::new();
    for half in [tag, channels] {
        format.extend(half.to_le_bytes());
    }
    for word in [8_000u32, 16_000 * u32::from(channels)] {
        format.extend(word.to_le_bytes());
    }
    for half in [2 * channels, 16] {
        format.extend(half.to_le_bytes());
    }
    let data: Vec<u8> = samples
        .iter()
        .flat_map(|sample| sample.to_le_bytes())
        .collect();
    let mut body = b"WAVE".to_vec();
    for (id, chunk) in [(*b"fmt ", format), (*b"data", data)] {
        body.extend(id);
        body.extend(
            u32::try_from(chunk.len())
                .expect("a small chunk")
                .to_le_bytes(),
        );
        body.extend(chunk);
    }
    let mut file = b"RIFF".to_vec();
    file.extend(
        u32::try_from(body.len())
            .expect("a small file")
            .to_le_bytes(),
    );
    file.extend(body);
    file
}

/// A bank of version 4 with no program or bus, an element for each of `paths` of the wave
/// class.
fn bank_file(paths: &[&str]) -> Vec<u8> {
    let mut file = b"SBKR".to_vec();
    for word in [4u32, 0, u32::try_from(paths.len()).expect("a few"), 0] {
        file.extend(word.to_le_bytes());
    }
    for path in paths {
        file.extend(path.as_bytes());
        file.push(0);
        let mut element = wave_id().to_le_bytes().to_vec();
        element.resize(0x50, 0);
        file.extend(element);
    }
    file
}

/// Eight frames of a mono ramp and of a stereo one.
const MONO: [i16; 8] = [0, 4096, 8192, 16384, -16384, -8192, -4096, 0];

fn stereo() -> Vec<i16> {
    MONO.iter().flat_map(|sample| [*sample, -*sample]).collect()
}

fn entries() -> Vec<ArchiveEntry<'static>> {
    vec![
        ArchiveEntry {
            path: "sound\\se\\a\\wave\\mono",
            class: "rSoundSourceMSADPCM",
            bytes: wave_file(1, &MONO, 1),
        },
        ArchiveEntry {
            path: "sound\\se\\a\\wave\\stereo",
            class: "rSoundSourceMSADPCM",
            bytes: wave_file(2, &stereo(), 1),
        },
        ArchiveEntry {
            path: "sound\\se\\a\\wave\\float",
            class: "rSoundSourceMSADPCM",
            bytes: wave_file(1, &MONO, 3),
        },
        ArchiveEntry {
            path: "sound\\se\\a\\a",
            class: "rSoundBank",
            bytes: bank_file(&[
                "sound\\se\\a\\wave\\mono",
                "sound\\se\\a\\wave\\stereo",
                "sound\\se\\a\\wave\\mono",
                "sound\\se\\a\\wave\\gone",
            ]),
        },
        ArchiveEntry {
            path: "sound\\se\\a\\old",
            class: "rSoundBank",
            bytes: {
                let mut bank = bank_file(&[]);
                bank[4] = 9;
                bank
            },
        },
    ]
}

/// The client of the sounds: one archive, and a loose stream that is no Ogg stream.
fn client() -> SyntheticClient {
    SyntheticClient::pc(BuildNumber::new(BUILD))
        .archive("sound/se_a.arc", &entries())
        .loose("sound/stream/broken.sngw", vec![1, 2, 3, 4, 5, 6, 7, 8])
}

fn opened() -> State {
    let mut state = State::new(at_once(), no_repaint()).expect("the cipher keys");
    state.open(client_of(
        Arc::new(client().source()),
        VersionList::Absent,
        None,
    ));
    state.receive();
    state
}

fn at(state: &State, path: &str) -> usize {
    state
        .tree
        .entries
        .iter()
        .position(|entry| entry.slashed() == path)
        .expect("the tree holds the path")
}

/// `path`'s sounds, decoded through the state.
fn sounds(path: &str) -> Asked<Vec<Clip>> {
    let mut state = opened();
    state.select(at(&state, path));
    state.receive();
    state.want_sounds();
    state.receive();
    state.sounds
}

/// Each clip's name and its summary or refusal.
fn listed(clips: &[Clip]) -> Vec<(String, Result<String, String>)> {
    clips
        .iter()
        .map(|clip| {
            (
                clip.name.clone(),
                clip.sound
                    .as_ref()
                    .map(|sound| sound.summary())
                    .map_err(Clone::clone),
            )
        })
        .collect()
}

#[rstest]
#[case::a_mono_wave("sound/se/a/wave/mono.xsew", &[("mono.xsew", Ok("PCM16, 8000 Hz, 1 channel, 0.00 s"))])]
#[case::a_stereo_wave("sound/se/a/wave/stereo.xsew", &[("stereo.xsew", Ok("PCM16, 8000 Hz, 2 channels, 0.00 s"))])]
#[case::a_bank_s_waves_each_once("sound/se/a/a.sbkr", &[
    ("sound\\se\\a\\wave\\mono", Ok("PCM16, 8000 Hz, 1 channel, 0.00 s")),
    ("sound\\se\\a\\wave\\stereo", Ok("PCM16, 8000 Hz, 2 channels, 0.00 s")),
    ("sound\\se\\a\\wave\\gone", Err("the client holds no such wave")),
])]
fn a_record_s_sounds_are_listed_with_their_rate_channels_and_length(
    #[case] path: &str,
    #[case] expected: &[(&str, Result<&str, &str>)],
) {
    let clips = match sounds(path) {
        Asked::Built(Some(Ok(clips))) => Some(clips),
        Asked::Built(Some(Err(_)) | None) | Asked::No | Asked::Building => None,
    }
    .expect("the record's sounds decode");
    let expected: Vec<(String, Result<String, String>)> = expected
        .iter()
        .map(|(name, shown)| {
            (
                (*name).to_owned(),
                shown.map(str::to_owned).map_err(str::to_owned),
            )
        })
        .collect();
    assert_eq!(listed(&clips), expected);
}

#[rstest]
#[case::a_wave_of_another_format("sound/se/a/wave/float.xsew", "format tag 3")]
#[case::a_bank_of_another_version("sound/se/a/old.sbkr", "version 9")]
#[case::a_loose_stream_that_is_no_ogg_stream("sound/stream/broken.sngw", "Ogg Vorbis")]
fn a_sound_the_library_refuses_carries_its_reason(#[case] path: &str, #[case] reason: &str) {
    let why = match sounds(path) {
        Asked::Built(Some(Ok(clips))) => clips.first().and_then(|clip| clip.sound.clone().err()),
        Asked::Built(Some(Err(why))) => Some(why),
        Asked::Built(None) | Asked::No | Asked::Building => None,
    }
    .expect("the sound is refused");
    assert!(why.contains(reason), "{why}");
}

#[test]
fn a_class_without_a_sound_has_none() {
    let mut state = State::new(at_once(), no_repaint()).expect("the cipher keys");
    state.open(client_of(
        Arc::new(crate::common::synthetic().source()),
        VersionList::Absent,
        None,
    ));
    state.receive();
    state.select(at(&state, "obj/m01/m01_BM.tex"));
    state.receive();
    state.want_sounds();
    state.receive();
    assert!(matches!(state.sounds, Asked::Built(None)));
}

/// `samples` of `channels` channels at 4 frames a second.
fn sound_of(channels: u16, samples: Vec<i16>) -> Sound {
    Sound::of(Pcm {
        encoding: "PCM16",
        channels,
        sample_rate: 4,
        samples,
    })
}

#[rstest]
#[case::mono(1, MONO.to_vec(), 8, "PCM16, 4 Hz, 1 channel, 2.00 s", [-0.5, 0.5])]
#[case::stereo(2, stereo(), 8, "PCM16, 4 Hz, 2 channels, 2.00 s", [-0.5, 0.5])]
#[case::empty(1, Vec::new(), 0, "PCM16, 4 Hz, 1 channel, 0.00 s", [0.0, 0.0])]
fn a_sound_s_frames_length_and_waveform(
    #[case] channels: u16,
    #[case] samples: Vec<i16>,
    #[case] frames: usize,
    #[case] summary: &str,
    #[case] extremes: [f32; 2],
) {
    let sound = sound_of(channels, samples);
    assert_eq!(sound.frames(), frames);
    assert_eq!(sound.summary(), summary);
    assert_eq!(sound.waveform.len(), frames.min(sound::COLUMNS));
    let low = sound
        .waveform
        .iter()
        .map(|[low, _]| *low)
        .fold(0.0, f32::min);
    let high = sound
        .waveform
        .iter()
        .map(|[_, high]| *high)
        .fold(0.0, f32::max);
    assert_eq!([low, high], extremes);
}

/// What the fake speaker was last asked: the frame it plays from, whether it is paused, and
/// the frames it reports played.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct Heard {
    from: Option<usize>,
    paused: bool,
    played: usize,
    ended: bool,
}

/// A speaker that plays nothing, its state shared with the test.
struct FakeSpeaker(Arc<Mutex<Heard>>);

impl Speaker for FakeSpeaker {
    fn play(&mut self, _sound: &Sound, from: usize) -> Result<(), String> {
        let mut heard = self.0.lock().map_err(|error| error.to_string())?;
        *heard = Heard {
            from: Some(from),
            ..Heard::default()
        };
        Ok(())
    }

    fn pause(&mut self) {
        self.0.lock().expect("the fake locks").paused = true;
    }

    fn resume(&mut self) {
        self.0.lock().expect("the fake locks").paused = false;
    }

    fn stop(&mut self) {
        *self.0.lock().expect("the fake locks") = Heard::default();
    }

    fn played(&self) -> usize {
        self.0.lock().expect("the fake locks").played
    }

    fn ended(&self) -> bool {
        self.0.lock().expect("the fake locks").ended
    }
}

fn fake() -> (Audio, Arc<Mutex<Heard>>) {
    let heard = Arc::new(Mutex::new(Heard::default()));
    (
        Audio::Device(Box::new(FakeSpeaker(Arc::clone(&heard)))),
        heard,
    )
}

fn played(heard: &Arc<Mutex<Heard>>, frames: usize) {
    heard.lock().expect("the fake locks").played = frames;
}

#[rstest]
#[case::play_from_the_start(&[Step::Play], Status::Playing, 0, Some(0))]
#[case::play_on_as_frames_play(&[Step::Play, Step::Played(3)], Status::Playing, 3, Some(0))]
#[case::pause_where_it_stands(&[Step::Play, Step::Played(3), Step::Pause], Status::Paused, 3, Some(0))]
#[case::stop_back_at_the_start(&[Step::Play, Step::Played(3), Step::Stop], Status::Stopped, 0, None)]
#[case::seek_while_playing(&[Step::Play, Step::Seek(5)], Status::Playing, 5, Some(5))]
#[case::seek_while_stopped_then_play(&[Step::Seek(6), Step::Play], Status::Playing, 6, Some(6))]
#[case::seek_past_the_end_stops_at_the_end(&[Step::Play, Step::Seek(100)], Status::Stopped, 8, None)]
#[case::seek_past_the_end_while_stopped(&[Step::Seek(100)], Status::Stopped, 8, None)]
#[case::played_to_the_end(&[Step::Play, Step::Played(20), Step::Tick], Status::Stopped, 8, None)]
#[case::ended_a_buffer_short_of_the_end(&[Step::Play, Step::Played(7), Step::Ended, Step::Tick], Status::Stopped, 8, None)]
#[case::play_after_the_end_starts_again(&[Step::Seek(100), Step::Play], Status::Playing, 0, Some(0))]
fn the_player_plays_pauses_stops_and_seeks(
    #[case] steps: &[Step],
    #[case] status: Status,
    #[case] position: usize,
    #[case] from: Option<usize>,
) {
    for channels in [1, 2] {
        let samples = if channels == 1 {
            MONO.to_vec()
        } else {
            stereo()
        };
        let sound = sound_of(channels, samples);
        let (audio, heard) = fake();
        let mut player = sound::Player::default();
        player.set_audio(audio);
        for step in steps {
            match step {
                Step::Play => player.play(&sound),
                Step::Pause => player.pause(&sound),
                Step::Stop => player.stop(),
                Step::Seek(frame) => player.seek(&sound, *frame),
                Step::Played(frames) => played(&heard, *frames),
                Step::Ended => heard.lock().expect("the fake locks").ended = true,
                Step::Tick => player.tick(&sound),
            }
        }
        assert_eq!(
            (
                player.status,
                player.position(&sound),
                player.refused.clone()
            ),
            (status, position, None),
            "{channels} channels"
        );
        assert_eq!(heard.lock().expect("the fake locks").from, from);
    }
}

/// One step of the player's table.
#[derive(Debug, Clone, Copy)]
enum Step {
    Play,
    Pause,
    Stop,
    Seek(usize),
    Played(usize),
    Ended,
    Tick,
}

#[test]
fn without_an_audio_device_the_player_says_why() {
    let sound = sound_of(1, MONO.to_vec());
    let mut player = sound::Player::default();
    player.set_audio(Audio::Unavailable("no output device".to_owned()));
    player.play(&sound);
    assert_eq!(
        (player.status, player.refused.as_deref()),
        (Status::Stopped, Some("no output device"))
    );
}

/// The window over the sounds' client, playing through `audio`.
fn window(audio: Audio) -> Harness<'static, Explorer> {
    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("the cipher keys");
    explorer.state.set_audio(audio);
    explorer.state.open(client_of(
        Arc::new(client().source()),
        VersionList::Absent,
        None,
    ));
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1200.0, 800.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, explorer: &mut Explorer| explorer.ui(ui), explorer);
    harness.run();
    harness
}

/// `path` selected through the state, then the sound tab shown.
fn shown(harness: &mut Harness<'static, Explorer>, path: &str) {
    let entry = at(&harness.state().state, path);
    harness.state_mut().state.select(entry);
    harness.run();
    harness.get_by_label("Sound").click();
    harness.run();
}

#[test]
fn the_sound_tab_is_driven_by_its_labels() {
    let (audio, heard) = fake();
    let mut harness = window(audio);
    shown(&mut harness, "sound/se/a/a.sbkr");
    harness.get_by_label_contains("3 sounds");
    harness.get_by_role_and_label(Role::Image, "Waveform");
    harness
        .get_by_label_contains("sound\\se\\a\\wave\\stereo: PCM16, 8000 Hz, 2 channels")
        .click();
    harness.run();
    assert_eq!(harness.state().state.player.clip, 1);
    harness.get_by_label("Play").click();
    harness.step();
    harness.get_by_label("Playing");
    assert_eq!(heard.lock().expect("the fake locks").from, Some(0));
    played(&heard, 3);
    harness.get_by_label("Pause").click();
    harness.run();
    harness.get_by_label("Paused");
    assert!(heard.lock().expect("the fake locks").paused);
    harness.get_by_label("Stop").click();
    harness.run();
    harness.get_by_label("Stopped");
    harness
        .get_by_label_contains("sound\\se\\a\\wave\\gone: refused")
        .click();
    harness.run();
    harness.get_by_label("Refused: the client holds no such wave");
}

#[rstest]
#[case::no_audio_device("sound/se/a/wave/mono.xsew", true, "Not played: no output device")]
#[case::a_refusal("sound/se/a/wave/float.xsew", false, "Refused: ")]
#[case::a_bank("sound/se/a/a.sbkr", false, "3 sounds")]
fn the_sound_tab_shows_what_each_record_has(
    #[case] path: &str,
    #[case] play: bool,
    #[case] shown_text: &str,
) {
    let mut harness = window(Audio::Unavailable("no output device".to_owned()));
    shown(&mut harness, path);
    if play {
        harness.get_by_label("Play").click();
        harness.run();
    }
    harness.get_by_label_contains(shown_text);
}
