//! WAV and FLAC audio encoders and clip/bank exporters.

use super::{ExportPayload, SoundFormat, open_records, selected_record};
use crate::sound::{self, Clip};
use crate::state::{Asked, State};
use ddon_export::sound::{self as audio, Pcm};
use std::collections::BTreeMap;

/// Encodes interleaved 16-bit PCM samples as WAV or FLAC.
pub fn encode_pcm(pcm: &Pcm, format: SoundFormat) -> Result<Vec<u8>, String> {
    match format {
        SoundFormat::Wav => audio::encode_wav(pcm),
        SoundFormat::Flac => audio::encode_flac(pcm),
    }
    .map_err(|error| error.to_string())
}

/// Exports one decoded sound clip as a WAV or FLAC file.
pub fn export_sound_clip(clip: &Clip, format: SoundFormat) -> Result<ExportPayload, String> {
    let sound = clip.sound.as_ref().map_err(Clone::clone)?;
    let bytes = encode_pcm(&sound.pcm, format)?;
    let stem = safe_stem(&clip.name);
    let ext = format.extension();
    Ok(ExportPayload::SingleFile {
        title: format!("Export Sound {}", format.label()),
        default_name: format!("{stem}.{ext}"),
        filter_name: format!("{} Audio (*.{ext})", format.label()),
        extensions: vec![ext.to_owned()],
        bytes,
        sidecars: BTreeMap::new(),
    })
}

/// Exports every decoded clip in `clips` (single file when one clip, folder when multiple).
pub fn export_sound_clips(clips: &[Clip], format: SoundFormat) -> Result<ExportPayload, String> {
    if clips.is_empty() {
        return Err("no decoded sound clips available".to_owned());
    }
    if clips.len() == 1 {
        return export_sound_clip(&clips[0], format);
    }
    let ext = format.extension();
    let mut files = BTreeMap::new();
    let mut first_err = None;
    for (idx, clip) in clips.iter().enumerate() {
        match &clip.sound {
            Ok(sound) => match encode_pcm(&sound.pcm, format) {
                Ok(bytes) => {
                    let base = safe_stem(&clip.name);
                    let mut name = format!("{base}.{ext}");
                    if files.contains_key(&name) {
                        name = format!("{base}_{idx:03}.{ext}");
                    }
                    files.insert(name, bytes);
                }
                Err(why) => {
                    first_err.get_or_insert(why);
                }
            },
            Err(why) => {
                first_err.get_or_insert_with(|| why.clone());
            }
        }
    }
    if files.is_empty() {
        return Err(first_err.unwrap_or_else(|| "no clips decoded".to_owned()));
    }
    Ok(ExportPayload::Folder {
        title: format!("Export Sound Clips as {}", format.label()),
        files,
    })
}

/// Exports the selected sound resource (active clip for single sounds or active bank clip;
/// when `all_clips` is true, exports every clip of a bank or request).
pub fn export_selected_sound(
    state: &State,
    format: SoundFormat,
    all_clips: bool,
) -> Result<ExportPayload, String> {
    if let Asked::Built(Some(Ok(clips))) = &state.sounds {
        return if all_clips || clips.len() <= 1 {
            export_sound_clips(clips, format)
        } else {
            let clip = clips
                .get(state.player.clip)
                .or_else(|| clips.first())
                .ok_or_else(|| "no sound clip selected".to_owned())?;
            export_sound_clip(clip, format)
        };
    }
    let selected = selected_record(state)?;
    let records = open_records(state)?;
    let clips = sound::of(selected, records)
        .ok_or_else(|| format!("{} is not a sound resource", selected.entry.class))??;
    if all_clips || clips.len() <= 1 {
        export_sound_clips(&clips, format)
    } else {
        let clip = clips
            .get(state.player.clip)
            .or_else(|| clips.first())
            .ok_or_else(|| "no sound clip selected".to_owned())?;
        export_sound_clip(clip, format)
    }
}

fn safe_stem(name: &str) -> String {
    let tail = name.rsplit(['\\', '/']).next().unwrap_or(name);
    let stem = tail.rsplit_once('.').map_or(tail, |(s, _)| s);
    let cleaned: String = stem
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "sound".to_owned()
    } else {
        cleaned
    }
}
