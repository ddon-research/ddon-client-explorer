//! The reservation a layout's load makes: `rLayout::load` (`rLayout.cpp`) sizes one buffer
//! from the first 21 of `mSetInfoNeedNums`, one count per `rLayout::SET_INFO_ALLOC` slot, and
//! each record of a slotted kind takes the next free object of its slot. A record past its
//! slot's count has no object to take. The kinds with no slot among the 21
//! (`cSetInfoOmBadStatus`, `cSetInfoOmBlock`, `cSetInfoOmEx`, `cSetInfoOmOldDoor`,
//! `cSetInfoOmOneWay` and `cSetInfoOmBreakTarget`) are each created with `newInstance` by
//! `rLayout::SetInfo::load`, and reserve nothing.

use super::{Info, SetInfos};

/// A slot whose records outnumber what the load reserves for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Overrun {
    /// The `SET_INFO_ALLOC` slot: the index in `mSetInfoNeedNums`.
    pub slot: usize,
    /// The slot's class.
    pub class: &'static str,
    /// `mSetInfoNeedNums[slot]`.
    pub reserved: u32,
    /// The records of the slot's class.
    pub records: usize,
    /// The index in the records of the first record past the reservation.
    pub first_past: usize,
}

impl std::fmt::Display for Overrun {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "records[{}]: {} {} records, past the {} mSetInfoNeedNums[{}] reserves; raise \
             mSetInfoNeedNums[{}] to {}",
            self.first_past,
            self.records,
            self.class,
            self.reserved,
            self.slot,
            self.slot,
            self.records
        )
    }
}

impl Info {
    /// The record's class and its `SET_INFO_ALLOC` slot, `None` for a kind the load creates
    /// one at a time.
    pub fn slot(&self) -> (&'static str, Option<usize>) {
        use Info as I;
        match self {
            I::Enemy(_) => ("cSetInfoEnemy", Some(0)),
            I::Npc(_) => ("cSetInfoNpc", Some(1)),
            I::GeneralPoint(_) => ("cSetInfoGeneralPoint", Some(2)),
            I::Om(_) => ("cSetInfoOm", Some(3)),
            I::OmBoard(_) => ("cSetInfoOmBoard", Some(4)),
            I::OmBowlOfLife(_) => ("cSetInfoOmBowlOfLife", Some(5)),
            I::OmCtrl(_) => ("cSetInfoOmCtrl", Some(6)),
            I::OmDoor(_) => ("cSetInfoOmDoor", Some(7)),
            I::OmElfSw(_) => ("cSetInfoOmElfSW", Some(8)),
            I::OmFall(_) => ("cSetInfoOmFall", Some(9)),
            I::OmGather(_) => ("cSetInfoOmGather", Some(10)),
            I::OmTreasureBox(_) => ("cSetInfoOmTreasureBox", Some(11)),
            I::OmHakuryuu(_) => ("cSetInfoOmHakuryuu", Some(12)),
            I::OmHeal(_) => ("cSetInfoOmHeal", Some(13)),
            I::OmLadder(_) => ("cSetInfoOmLadder", Some(14)),
            I::OmLever(_) => ("cSetInfoOmLever", Some(15)),
            I::OmNav(_) => ("cSetInfoOmNav", Some(16)),
            I::OmRange(_) => ("cSetInfoOmRange", Some(17)),
            I::OmText(_) => ("cSetInfoOmText", Some(18)),
            I::OmWall(_) => ("cSetInfoOmWall", Some(19)),
            I::OmWarp(_) => ("cSetInfoOmWarp", Some(20)),
            I::OmBadStatus(_) => ("cSetInfoOmBadStatus", None),
            I::OmBlock(_) => ("cSetInfoOmBlock", None),
            I::OmEx(_) => ("cSetInfoOmEx", None),
            I::OmOldDoor(_) => ("cSetInfoOmOldDoor", None),
            I::OmOneWay(_) => ("cSetInfoOmOneWay", None),
            I::OmBreakTarget(_) => ("cSetInfoOmBreakTarget", None),
        }
    }
}

impl SetInfos {
    /// Each slot whose records outnumber `mSetInfoNeedNums`' count for it, in slot order.
    pub fn reservation_overruns(&self) -> Vec<Overrun> {
        let mut overruns: Vec<Overrun> = Vec::new();
        let mut counts = [0usize; super::NEED_NUMS];
        for (at, record) in self.records.iter().enumerate() {
            let (class, Some(slot)) = record.info.slot() else {
                continue;
            };
            let (Some(count), Some(&reserved)) = (counts.get_mut(slot), self.need_nums.get(slot))
            else {
                continue;
            };
            *count += 1;
            if usize::try_from(reserved).is_ok_and(|reserved| *count <= reserved) {
                continue;
            }
            match overruns.iter_mut().find(|overrun| overrun.slot == slot) {
                Some(overrun) => overrun.records = *count,
                None => overruns.push(Overrun {
                    slot,
                    class,
                    reserved,
                    records: *count,
                    first_past: at,
                }),
            }
        }
        overruns.sort_by_key(|overrun| overrun.slot);
        overruns
    }
}
