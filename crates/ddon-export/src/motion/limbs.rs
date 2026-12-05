//! A limb's tracks are written together or not at all.
//!
//! A limb is three joints in a row. The tracks of the first two turn them, and the end's
//! rotation and translation tracks are targets in the model's space, which the pose solves the
//! limb to. A document that moves the limb changes all of them at once, so one written without
//! another leaves the limb where neither the document nor the list had it. Where a track of a
//! limb is `not-applied`, the limb's other edits are held back with it, each naming the limb and
//! the track that held it back.

use super::Outcome;
use super::sidecar::MotionMap;
use std::collections::BTreeMap;

/// The largest usage code of a joint's own tracks: its rotation, translation and scale.
const JOINT_USAGES: u8 = 2;

/// The tracks of `map`'s limbs that `outcomes` wrote while another track of their limb was not
/// applied, each with why it is held back.
pub(super) fn held_back(map: &MotionMap, outcomes: &[Outcome]) -> BTreeMap<usize, String> {
    let mut held = BTreeMap::new();
    for chain in &map.chains {
        let numbers = [chain.root_no, chain.mid_no, chain.end_no];
        let tracks: Vec<usize> = map
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, track)| track.usage <= JOINT_USAGES && numbers.contains(&track.jnt_no))
            .map(|(index, _)| index)
            .collect();
        let refused = tracks.iter().find_map(|&track| match outcomes.get(track) {
            Some(Outcome::NotApplied(why)) => Some((track, why)),
            _ => None,
        });
        let Some((refused, why)) = refused else {
            continue;
        };
        for &track in &tracks {
            if matches!(
                outcomes.get(track),
                Some(Outcome::ReEncoded | Outcome::Relaid(_))
            ) {
                held.insert(
                    track,
                    format!(
                        "the limb of joints {}, {} and {} is written together, and its track \
                         {refused} was not applied: {why}",
                        chain.root_no, chain.mid_no, chain.end_no
                    ),
                );
            }
        }
    }
    held
}
