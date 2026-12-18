//! Synthetic event, audio, scheduler, and AI FSM fixtures.

pub mod fsm;
pub mod scheduler;

use ddon_client::core::Resource;
use ddon_client::dti::type_id_of_class;
use ddon_client::stream_request::{SoundStreamRequest, StreamFormat, StreamInfo, StreamRequest};
use ddon_client::wave::{Chunk, Wave};
use ddon_client::{Layout, Text};

/// Canonical deterministic 8 kHz mono 8-sample PCM WAV waveform.
pub const DEFAULT_PCM_SAMPLES: [i16; 8] = [0, 4096, 8192, 16384, -16384, -8192, -4096, 0];

/// Build a canonical PCM WAV byte stream from `sample_rate`, `channels`, and `samples`.
pub fn pcm_wave_bytes(sample_rate: u32, channels: u16, samples: &[i16]) -> Vec<u8> {
    let block_align = channels * 2;
    let byte_rate = sample_rate * u32::from(block_align);
    let mut fmt = Vec::with_capacity(16);
    for half in [1_u16, channels] {
        fmt.extend(half.to_le_bytes());
    }
    for word in [sample_rate, byte_rate] {
        fmt.extend(word.to_le_bytes());
    }
    for half in [block_align, 16_u16] {
        fmt.extend(half.to_le_bytes());
    }
    let data: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
    Wave {
        chunks: vec![Chunk::read(*b"fmt ", fmt), Chunk::Data { bytes: data }],
        trailer: Vec::new(),
    }
    .write(Layout::Pc)
    .expect("PCM wave writes")
}

/// Build the canonical deterministic 8 kHz mono 8-sample PCM WAV fixture.
pub fn build_pcm_wave_bytes() -> Vec<u8> {
    pcm_wave_bytes(8_000, 1, &DEFAULT_PCM_SAMPLES)
}

/// Build a silent mono 16-bit PCM WAV fixture at `sample_rate` with `sample_count` zero samples.
pub fn silent_pcm_wave_bytes(sample_rate: u32, sample_count: usize) -> Vec<u8> {
    let samples = vec![0_i16; sample_count];
    pcm_wave_bytes(sample_rate, 1, &samples)
}

/// Build an `.stqr` (`rSoundStreamRequest` v2) resource referencing `wave_path` with explicit
/// format parameters.
pub fn stream_request_bytes(
    wave_path: &str,
    stream_length: u32,
    sample_num: u32,
    channel_num: u32,
    sample_rate: u32,
    dti_id: u32,
) -> Vec<u8> {
    SoundStreamRequest::V2(StreamRequest {
        streams: vec![StreamInfo {
            path: Some(Text::from(wave_path)),
            format: StreamFormat {
                stream_length,
                sample_num,
                channel_num,
                sample_rate,
                loop_start: 0,
                loop_end: 0,
                dti_id,
                format: 0,
            },
        }],
        elements: Vec::new(),
        speaker_sets: Vec::new(),
        speakers: Vec::new(),
        curves: Vec::new(),
        curve_elements: Vec::new(),
    })
    .write(Layout::Pc)
    .expect("stqr writes")
}

/// Build the canonical deterministic `.stqr` fixture referencing `wave_path` as an 8 kHz mono
/// MSADPCM stream matching [`build_pcm_wave_bytes`].
pub fn build_stqr_bytes(wave_path: &str) -> Vec<u8> {
    let dti = type_id_of_class("rSoundSourceMSADPCM").expect("rSoundSourceMSADPCM DTI");
    stream_request_bytes(wave_path, 320, 8, 1, 8_000, dti)
}
