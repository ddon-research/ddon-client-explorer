//! What the sound family adds to the whole folder's checks; its rows read the
//! client's files through the command line.

use crate::support::FamilyInfo;
use ddon_schema::core::Resource;
use ddon_schema::sound_source_ogg::OggVorbis;

pub(crate) const FAMILY: FamilyInfo = FamilyInfo {
    versioned: &[
        "rSoundBank",
        "rSoundRequest",
        "rSoundStreamRequest",
        "rSoundSubMixer",
        "rSoundHitInfo",
    ],
    same_crossed: &["rSoundSubMixer", "rSoundHitInfo"],
    beside_rom: &[OggVorbis::CLASS],
    ..FamilyInfo::NONE
};
