//! Multi-channel audio downmix, stereo pair isolation, and sound-tab mix selector tests.

use crate::common::{BUILD, at_once, client_of, no_repaint};
use crate::edit_fixes::platform;
use ddon_client::BuildNumber;
use ddon_client_fs::VersionList;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::ArchiveEntry;
use ddon_gui::sound::{Audio, Sound, Speaker, Status};
use ddon_gui::state::AudioMixMode;
use ddon_gui::ui::Explorer;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rstest::rstest;
use std::sync::{Arc, Mutex};

/// A RIFF WAVE file of 16-bit PCM: `channels` channels at 48,000 Hz, `samples` interleaved.
fn pcm16_wave(channels: u16, samples: &[i16]) -> Vec<u8> {
    let mut format = Vec::new();
    for half in [1u16, channels] {
        format.extend(half.to_le_bytes());
    }
    let byte_rate = 48_000u32 * 2 * u32::from(channels);
    for word in [48_000u32, byte_rate] {
        format.extend(word.to_le_bytes());
    }
    for half in [2 * channels, 16] {
        format.extend(half.to_le_bytes());
    }
    let data: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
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

#[test]
fn downmix_6ch_long_buffer_is_continuous_without_dropping_or_rotating() {
    let frames = 25_000usize;
    let frame = [0.1_f32, -0.1, 0.2, -0.2, 0.3, -0.3];
    let mut samples = Vec::with_capacity(frames * 6);
    for _ in 0..frames {
        samples.extend_from_slice(&frame);
    }
    assert!(samples.len() > 100_000);

    let out = platform::downmix_to_stereo(6, &samples, platform::AudioMixMode::StereoDownmix);
    assert_eq!(out.len(), frames * 2);

    let k = std::f32::consts::FRAC_1_SQRT_2;
    let norm = 1.0 / (1.0 + 2.0 * k);
    let expected_l = (0.1 + k * 0.2 + k * 0.3) * norm;
    let expected_r = (-0.1 + k * 0.2 + k * -0.3) * norm;
    for pair in out.as_chunks::<2>().0 {
        assert!((pair[0] - expected_l).abs() < 1e-5, "left={}", pair[0]);
        assert!((pair[1] - expected_r).abs() < 1e-5, "right={}", pair[1]);
    }

    // Center (ch 2) folds equally to L and R while LFE (ch 3) is omitted from stereo downmix.
    let center_lfe_only: Vec<f32> = [0.0, 0.0, 0.4, -0.9, 0.0, 0.0].repeat(1_000);
    let out_clfe =
        platform::downmix_to_stereo(6, &center_lfe_only, platform::AudioMixMode::StereoDownmix);
    assert!((out_clfe[0] - k * 0.4 * norm).abs() < 1e-5);
    assert!((out_clfe[1] - k * 0.4 * norm).abs() < 1e-5);

    // Surrounds RL (ch 4) and RR (ch 5) fold into L and R respectively.
    let surrounds_only: Vec<f32> = [0.0, 0.0, 0.0, 0.0, -0.6, 0.7].repeat(1_000);
    let out_surr =
        platform::downmix_to_stereo(6, &surrounds_only, platform::AudioMixMode::StereoDownmix);
    assert!((out_surr[0] + k * 0.6 * norm).abs() < 1e-5);
    assert!((out_surr[1] - k * 0.7 * norm).abs() < 1e-5);
}

#[test]
fn downmix_6ch_normalizes_peaks_above_one() {
    // ITU-R BS.775 normalization keeps unity inputs within [-1.0, 1.0] without clipping;
    // inputs > 1.0 still trigger peak normalization.
    let unity = [1.0_f32, -1.0, 1.0, -1.0, 1.0, -1.0].repeat(512);
    let out_unity = platform::downmix_to_stereo(6, &unity, platform::AudioMixMode::StereoDownmix);
    assert_eq!(out_unity.len(), 512 * 2);
    for &sample in &out_unity {
        assert!(sample.abs() <= 1.0 + 1e-6, "clipped sample {sample}");
    }
    assert!((out_unity[0] - 1.0).abs() < 1e-5);

    let over = [2.0_f32, -2.0, 2.0, 0.0, 2.0, -2.0].repeat(64);
    let out_over = platform::downmix_to_stereo(6, &over, platform::AudioMixMode::StereoDownmix);
    for &sample in &out_over {
        assert!(sample.abs() <= 1.0 + 1e-6, "clipped sample {sample}");
    }
    assert!((out_over[0] - 1.0).abs() < 1e-5);
}

#[rstest]
#[case::pair_1_2(platform::AudioMixMode::Pair1_2, [0.1_f32, -0.2])]
#[case::pair_3_4(platform::AudioMixMode::Pair3_4, [0.3_f32, -0.4])]
#[case::pair_5_6(platform::AudioMixMode::Pair5_6, [0.5_f32, -0.6])]
fn downmix_pair_selection_isolates_intended_stereo_pair(
    #[case] mode: platform::AudioMixMode,
    #[case] expected: [f32; 2],
) {
    let frames = 20_000usize;
    let samples = [0.1_f32, -0.2, 0.3, -0.4, 0.5, -0.6].repeat(frames);
    let out = platform::downmix_to_stereo(6, &samples, mode);
    assert_eq!(out.len(), frames * 2);
    for pair in out.as_chunks::<2>().0 {
        assert!((pair[0] - expected[0]).abs() < 1e-6);
        assert!((pair[1] - expected[1]).abs() < 1e-6);
    }
}

#[test]
fn downmix_handles_mono_stereo_other_multichannel_and_zero_channels() {
    let mono = [0.25_f32, -0.5, 0.75];
    assert_eq!(
        platform::downmix_to_stereo(1, &mono, platform::AudioMixMode::StereoDownmix),
        mono
    );

    let stereo = [0.25_f32, -0.25, 0.5, -0.5];
    assert_eq!(
        platform::downmix_to_stereo(2, &stereo, platform::AudioMixMode::Pair3_4),
        stereo
    );

    let quad = [0.8_f32, -0.4, 0.6, -0.8, 0.2, 0.1, -0.1, 0.3];
    let out4 = platform::downmix_to_stereo(4, &quad, platform::AudioMixMode::StereoDownmix);
    assert_eq!(out4.len(), 4);
    for &sample in &out4 {
        assert!(sample.abs() <= 1.0 + 1e-6);
    }

    assert_eq!(
        platform::downmix_to_stereo(0, &mono, platform::AudioMixMode::StereoDownmix),
        [] as [f32; 0]
    );
}

#[derive(Debug, Default, Clone)]
struct RecordedPlay {
    channels: u16,
    samples: Vec<i16>,
    from: usize,
}

struct CapturingSpeaker {
    plays: Arc<Mutex<Vec<RecordedPlay>>>,
    volumes: Arc<Mutex<Vec<f32>>>,
}

impl Speaker for CapturingSpeaker {
    fn play(&mut self, sound: &Sound, from: usize) -> Result<(), String> {
        self.plays
            .lock()
            .map_err(|e| e.to_string())?
            .push(RecordedPlay {
                channels: sound.pcm.channels,
                samples: sound.pcm.samples.clone(),
                from,
            });
        Ok(())
    }

    fn pause(&mut self) {}

    fn resume(&mut self) {}

    fn stop(&mut self) {}

    fn played(&self) -> usize {
        0
    }

    fn ended(&self) -> bool {
        false
    }

    fn set_volume(&mut self, volume: f32) {
        self.volumes.lock().expect("volumes lock").push(volume);
    }
}

fn multichannel_client() -> SyntheticClient {
    let mono_samples = vec![4096_i16; 64];
    let stereo_samples: Vec<i16> = [4096_i16, -4096].repeat(64);
    let six_ch_samples: Vec<i16> = [2048_i16, -2048, 8192, -8192, 16384, -16384].repeat(64);
    SyntheticClient::pc(BuildNumber::new(BUILD)).archive(
        "sound/bgm.arc",
        &[
            ArchiveEntry {
                path: "sound\\bgm\\mono",
                class: "rSoundSourceMSADPCM",
                bytes: pcm16_wave(1, &mono_samples),
            },
            ArchiveEntry {
                path: "sound\\bgm\\stereo",
                class: "rSoundSourceMSADPCM",
                bytes: pcm16_wave(2, &stereo_samples),
            },
            ArchiveEntry {
                path: "sound\\bgm\\six",
                class: "rSoundSourceMSADPCM",
                bytes: pcm16_wave(6, &six_ch_samples),
            },
        ],
    )
}

fn open_sound_tab(harness: &mut Harness<'static, Explorer>, path: &str) {
    let entry = harness
        .state()
        .state
        .tree
        .entries
        .iter()
        .position(|e| e.slashed() == path)
        .expect("entry exists in tree");
    harness.state_mut().state.select(entry);
    harness.run();
    harness.get_by_label("Sound").click();
    harness.run();
}

#[test]
fn viewsound_renders_mix_selector_for_6ch_hides_for_1ch_2ch_and_retriggers_on_switch() {
    let plays = Arc::new(Mutex::new(Vec::new()));
    let volumes = Arc::new(Mutex::new(Vec::new()));
    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("the cipher keys");
    explorer
        .state
        .set_audio(Audio::Device(Box::new(CapturingSpeaker {
            plays: Arc::clone(&plays),
            volumes: Arc::clone(&volumes),
        })));
    explorer.state.open(client_of(
        Arc::new(multichannel_client().source()),
        VersionList::Absent,
        None,
    ));
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1200.0, 800.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, explorer: &mut Explorer| explorer.ui(ui), explorer);
    harness.run();

    // 1-channel sound hides mix selector.
    open_sound_tab(&mut harness, "sound/bgm/mono.xsew");
    assert!(harness.query_by_label("All / Downmix").is_none());
    assert!(harness.query_by_label("Ch 1-2").is_none());

    // 2-channel sound hides mix selector.
    open_sound_tab(&mut harness, "sound/bgm/stereo.xsew");
    assert!(harness.query_by_label("All / Downmix").is_none());
    assert!(harness.query_by_label("Ch 3-4").is_none());

    // 6-channel sound renders all four mix options and plays stereo.
    open_sound_tab(&mut harness, "sound/bgm/six.xsew");
    harness.get_by_label("All / Downmix");
    harness.get_by_label("Ch 1-2");
    harness.get_by_label("Ch 3-4");
    harness.get_by_label("Ch 5-6");

    harness.get_by_label("Play").click();
    harness.step();
    assert_eq!(harness.state().state.player.status, Status::Playing);
    {
        let log = plays.lock().expect("plays locks");
        assert_eq!(log.len(), 1);
        assert_eq!(log[0].channels, 2);
        assert_eq!(log[0].from, 0);
        assert_eq!(log[0].samples.len(), 64 * 2);
    }

    // Switching to Ch 3-4 while playing re-triggers stereo playback with channels 3-4.
    harness.get_by_label("Ch 3-4").click();
    harness.step();
    assert_eq!(harness.state().state.audio_mix_mode, AudioMixMode::Pair3_4);
    {
        let log = plays.lock().expect("plays locks");
        assert_eq!(log.len(), 2);
        assert_eq!(log[1].channels, 2);
        assert_eq!(log[1].samples[0], 8192);
        assert_eq!(log[1].samples[1], -8192);
    }

    // Switching to Ch 5-6 while playing re-triggers stereo playback with channels 5-6.
    harness.get_by_label("Ch 5-6").click();
    harness.step();
    assert_eq!(harness.state().state.audio_mix_mode, AudioMixMode::Pair5_6);
    {
        let log = plays.lock().expect("plays locks");
        assert_eq!(log.len(), 3);
        assert_eq!(log[2].channels, 2);
        assert_eq!(log[2].samples[0], 16384);
        assert_eq!(log[2].samples[1], -16384);
    }

    // Adjusting mute / volume updates speaker.set_volume live without re-triggering play().
    let plays_before = plays.lock().expect("plays locks").len();
    harness.get_by_label("Mute").click();
    harness.run_steps(2);
    assert_eq!(plays.lock().expect("plays locks").len(), plays_before);
    assert_eq!(
        volumes.lock().expect("volumes locks").last().copied(),
        Some(0.0)
    );

    harness.get_by_label("Unmute").click();
    harness.run_steps(2);
    assert_eq!(plays.lock().expect("plays locks").len(), plays_before);
    assert_eq!(
        volumes.lock().expect("volumes locks").last().copied(),
        Some(1.0)
    );
}
