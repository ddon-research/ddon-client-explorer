//! Audio dependency chains:
//! - `rSoundRequest` (`.srqr`) names its `rSoundBank` (`.sbkr`) files in `bank_paths`
//!   (`rSoundRequest.h`);
//! - `rSoundBank` (`.sbkr`) names each wave element's source by its `mDTIID` and path
//!   (`rSoundBank.h`, typically `rSoundSourceMSADPCM`, `.xsew`);
//! - `rSoundStreamRequest` (`.stqr`) names each stream's source by its `StreamInfo::mDTIID`
//!   and path (`rSoundStreamRequest.h`, typically `rSoundSourceOggVorbis`, `.sngw`).

use super::{Edge, Need, Reference, ReferenceError, ResourceKey, push_text_ref};
use crate::Layout;
use crate::core::Resource;
use crate::dti::type_id_of_class;
use crate::sound_bank::SoundBank;
use crate::sound_request::SoundRequest;
use crate::sound_source_ogg::OggVorbis;
use crate::stream_request::SoundStreamRequest;
use crate::wave::Wave;

/// A sound request's bank references (`rSoundRequest::bank_paths` -> `rSoundBank`).
pub(super) fn sound_request(
    bytes: &[u8],
    layout: Layout,
) -> Result<Vec<Reference>, ReferenceError> {
    let request = match SoundRequest::read(bytes, layout)? {
        SoundRequest::V3(request) => request,
        SoundRequest::Unknown { version, .. } => {
            return Err(ReferenceError::Version {
                class: SoundRequest::CLASS,
                version,
            });
        }
    };
    let mut references = Vec::new();
    for path in &request.bank_paths {
        push_text_ref(&mut references, Edge::SoundBank, SoundBank::CLASS, path)?;
    }
    Ok(references)
}

/// A sound bank's wave references (`rSoundBank::Element` -> `element.dti_id`).
pub(super) fn sound_bank(bytes: &[u8], layout: Layout) -> Result<Vec<Reference>, ReferenceError> {
    let bank = match SoundBank::read(bytes, layout)? {
        SoundBank::V4(bank) => bank,
        SoundBank::Unknown { version, .. } => {
            return Err(ReferenceError::Version {
                class: SoundBank::CLASS,
                version,
            });
        }
    };
    let default_wave =
        type_id_of_class(Wave::CLASS).ok_or_else(|| ReferenceError::UnknownClass {
            class: Wave::CLASS.to_owned(),
        })?;
    let mut references = Vec::new();
    for element in &bank.elements {
        let path = String::from_utf8_lossy(element.path.as_bytes()).into_owned();
        if path.is_empty() {
            continue;
        }
        let type_id = if element.dti_id != 0 {
            element.dti_id
        } else {
            default_wave
        };
        references.push(Reference {
            edge: Edge::SoundWave,
            key: ResourceKey::Path { type_id, path },
            need: Need::Required,
        });
    }
    Ok(references)
}

/// `rSoundSourceOggVorbis`'s DTI id in `StreamInfo::mDTIID` (`rSoundStreamRequest.h`):
/// streams are loose `.sngw` files under the native folder rather than archive DTI entries.
const OGG_VORBIS_DTI: u32 = 0x255d_51cd;

/// A sound stream request's stream references (`rSoundStreamRequest::StreamInfo` -> `dti_id`).
pub(super) fn stream_request(
    bytes: &[u8],
    layout: Layout,
) -> Result<Vec<Reference>, ReferenceError> {
    let request = match SoundStreamRequest::read(bytes, layout)? {
        SoundStreamRequest::V2(request) => request,
        SoundStreamRequest::Unknown { version, .. } => {
            return Err(ReferenceError::Version {
                class: SoundStreamRequest::CLASS,
                version,
            });
        }
    };
    let mut references = Vec::new();
    for stream in &request.streams {
        let Some(path) = &stream.path else {
            continue;
        };
        let path = String::from_utf8_lossy(path.as_bytes()).into_owned();
        if path.is_empty() {
            continue;
        }
        let key = if stream.format.dti_id == 0 || stream.format.dti_id == OGG_VORBIS_DTI {
            ResourceKey::File(format!(
                "{}.{}",
                path.replace('\\', "/"),
                OggVorbis::EXTENSION
            ))
        } else {
            ResourceKey::Path {
                type_id: stream.format.dti_id,
                path,
            }
        };
        references.push(Reference {
            edge: Edge::SoundStream,
            key,
            need: Need::Required,
        });
    }
    Ok(references)
}
