//! Which layouts the game places at a layout group's offset.
//!
//! `cLayoutSetOm::createUnitOm` and `cLayoutSetNpc::createControl` add the group's
//! `mPartsOffset` to each record's position where the group's `mDataCommon` sets `mIsParts`.
//! `cGroupParam::load` reads no `mPartsOffset`, and the constructor sets it to zero, so a group
//! of a stage's own lists places its objects where its records say, whatever the bit in its
//! file. Only `cPartsGroupList::init` sets the bit and a non-zero offset: on each group of a
//! parts list (`scr\pd\pdNNN\etc\pdNNN_AA_s` or `_p`), from the stage-custom parts' spacing and
//! the area's depth, which are known only when the stage is built. The layouts those groups
//! place are the parts layouts, `scr\pd\pdNNN\etc\pdNNN_AAm00n_<type><group>`
//! (`sSetManager::createLotPartsSub`).
//!
//! So the scene places each record of a stage layout at its own place, and names each parts
//! layout it places, whose records `stage import` does not move.

use super::sidecar::PlacedLayout;

/// The folder of the parts layouts, the layouts a parts group places at its run-time offset.
const PARTS_FOLDER: &str = "scr\\pd\\";

/// The path of each layout of `layouts` that is a parts layout, placed at a parts group's
/// run-time offset.
pub(super) fn parts_layouts(layouts: &[PlacedLayout]) -> Vec<String> {
    layouts
        .iter()
        .filter(|layout| layout.file.starts_with(PARTS_FOLDER))
        .map(|layout| layout.file.clone())
        .collect()
}
