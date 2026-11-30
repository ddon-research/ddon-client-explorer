//! rLayout (`.lot`): what a stage places and where, one set-info record each, 13,648 loose
//! files on the PC client.
//!
//! `rLayout::load` (`recompilation/src/DD_ONLINE/prog/rLayout.cpp:62`) reads, through an
//! `MtDataReader`: the magic `lot\0` and the version 0x75 (`u32` each), `mSetInfoNeedNums`
//! (22 `u32`s), a record count (`u32`), then each `rLayout::SetInfo` by `SetInfo::load`
//! (`rLayout.cpp:798`): `mID` (`s32`), a kind (`s32`) that `nLayout::getSetInfoDtiFromTable`
//! (`nLayout.cpp:113`, the 27 classes of `SetInfoDtiTable`) turns into a `cSetInfo` class,
//! then that class's `load`. A kind past the table's 27 classes fails the load.
//!
//! Each class's `load` reads its own members and then calls its base's (`cSetInfoOm.cpp`,
//! `cSetInfoEnemy.cpp`, `cSetInfoNpc.cpp`, `cSetInfoCoord.cpp:56`), except
//! `cSetInfoGeneralPoint::load` (`cSetInfoGeneralPoint.cpp:30`), which reads its base's
//! first; `cSetInfoCharacter::load` is `cSetInfoCoord`'s. Every read is `nDDOIO`'s or
//! `MtDataReader`'s, so [`crate::tbl2`]'s kinds read them: a bool as one byte, a string to a
//! NUL, `cResPath` as a `u64`, a counted array as a count and its words. `cSetInfoOmRange::load`
//! is not known; its fields are those `cSetInfoOmRange::save` writes, and no PC file
//! holds one. The member offsets are DWARF's.
//!
//! No record holds a pointer, so the PC and PS4 layouts are the same bytes.

use crate::core::{Ctx, FieldTable, Parsed, Ps4Route, Resource};
use crate::stream::{Reader, Writer};
use crate::tbl2::{Field, Kind, Value, read_record, write_record};
use crate::{Error, FieldRow, Layout, expect};
use serde::{Deserialize, Serialize};

/// The magic, `lot\0`.
pub const MAGIC: u32 = 0x0074_6f6c;
/// The version the load takes.
pub const VERSION: u32 = 0x75;
/// `mSetInfoNeedNums`'s length.
pub const NEED_NUMS: usize = 22;

/// A layout file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StageLayout {
    /// `mSetInfoNeedNums`: the records the load reserves per `SET_INFO_ALLOC` slot, as the file
    /// holds them (30 files hold `cSetInfoOmBadStatus` records with 0 in its slot).
    pub need_nums: [u32; NEED_NUMS],
    pub records: Vec<SetInfo>,
}

/// `rLayout::SetInfo`: its id, its class's index in [`KINDS`] and that class's reads.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SetInfo {
    /// `mID`.
    pub id: i32,
    /// The class's index in `nLayout::SetInfoDtiTable`.
    pub kind: u32,
    /// The class's reads in [`SetInfoKind::fields`]' order.
    pub values: Vec<Value>,
}

/// A `cSetInfo` class: its name and its reads, each class's own in the order its `load` makes
/// them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SetInfoKind {
    pub class: &'static str,
    pub segments: &'static [&'static [Field]],
}

impl SetInfoKind {
    /// The reads, in order.
    pub fn fields(&self) -> impl Iterator<Item = &'static Field> {
        self.segments.iter().flat_map(|segment| segment.iter())
    }
}

const fn f(name: &'static str, kind: Kind, offset: usize) -> Field {
    Field {
        name,
        kind,
        member_offset: Some(offset),
    }
}

/// `cSetInfoCoord::load`.
const COORD: &[Field] = &[
    f("mName", Kind::String, 0x8),
    f("mUnitID", Kind::S32, 0x34),
    f("mPosition", Kind::Vector3, 0x10),
    f("mAngle", Kind::Vector3, 0x1c),
    f("mScale", Kind::Vector3, 0x28),
    f("mAreaHitNo", Kind::S32, 0x38),
];

/// `cSetInfoOm::load`'s own reads (`cSetInfoOm.cpp:94`).
const OM: &[Field] = &[
    f("mDisableEffect", Kind::Bool, 0x44),
    f("mDisableOnlyEffect", Kind::Bool, 0x45),
    f("mOpenFlag", Kind::Bool, 0x46),
    f("mEnableSyncLight", Kind::Bool, 0x47),
    f("mEnableZone", Kind::Bool, 0x48),
    f("mInitMtnNo", Kind::U32, 0x4c),
    f("mAreaMasterNo", Kind::U32, 0x50),
    f("mAreaReleaseNo", Kind::U16, 0x54),
    f("mAreaReleaseON", Kind::Bool, 0x56),
    f("mAreaReleaseOFF", Kind::Bool, 0x57),
    f("mWarpPointId", Kind::U32, 0x58),
    f("mKeyNo", Kind::U32, 0x5c),
    f("mIsBreakLink", Kind::Bool, 0x60),
    f("mIsBreakQuest", Kind::Bool, 0x61),
    f("mBreakKind", Kind::U16, 0x62),
    f("mBreakGroup", Kind::U16, 0x64),
    f("mBreakID", Kind::U16, 0x66),
    f("mQuestFlag", Kind::U32, 0x68),
    f("mIsNoSbc", Kind::Bool, 0x6c),
    f("mIsMyQuest", Kind::Bool, 0x6d),
];

const ENEMY: &[Field] = &[
    f("mGroup", Kind::S32, 0x48),
    f("mPresetKind", Kind::S32, 0x44),
    f("mEmReactNo", Kind::U32, 0x4c),
    f("mSubGroupNo", Kind::S32, 0x50),
    f("mReturnPoint2nd", Kind::Bool, 0x54),
];

const NPC: &[Field] = &[
    f("mNpcId", Kind::S32, 0x44),
    f("mFilePath", Kind::String, 0x48),
    f("mIsCommunicate", Kind::Bool, 0x68),
    f("mClothType", Kind::U8, 0x69),
    f("mDefNPCMotCategory", Kind::S8, 0x6a),
    f("mDefNPCMotNo", Kind::S8, 0x6b),
    f("mThinkIndex", Kind::U16, 0x6e),
    f("mJobLv", Kind::U16, 0x70),
    f("mLantern", Kind::U8, 0x6c),
    f("mDisableScrAdj", Kind::Bool, 0x72),
    f("mDisableLedgerFinger", Kind::Bool, 0x73),
    f("mIsForceListTalk", Kind::Bool, 0x74),
    f("mIsAttand", Kind::Bool, 0x75),
    f("mDisableTouchAction", Kind::Bool, 0x76),
    f("mDispElseQuestTalk", Kind::Bool, 0x77),
];

const GENERAL_POINT: &[Field] = &[
    f("mRadius", Kind::F32, 0x44),
    f("mObjectID", Kind::S32, 0x48),
    f("mGroup", Kind::S32, 0x4c),
];

/// `cSetInfoOmGather::load`'s and `cSetInfoOmTreasureBox::load`'s own reads.
const GATHER: &[Field] = &[
    f("mItemListID", Kind::U32, 0x70),
    f("mGatheringType", Kind::U32, 0x74),
    f("mIsGatherEnemy", Kind::Bool, 0x78),
];

const WARP: &[Field] = &[
    f("mStageNo", Kind::Words, 0x70),
    f("mStartPosNo", Kind::Words, 0x7c),
    f("mQuestNo", Kind::Words, 0x88),
    f("mFlagNo", Kind::Words, 0x94),
    f("mSpotId", Kind::Words, 0xa0),
    f("mTextType", Kind::U32, 0xac),
    f("mTextQuestNo", Kind::U32, 0xb0),
    f("mTextNo", Kind::U32, 0xb4),
];

/// One `cSetInfoOmCtrl::cLinkParam`'s reads at `mLinkParam[$index]` (0x28 bytes each).
macro_rules! link {
    ($index:literal, $at:literal) => {
        [
            f(
                concat!("mLinkParam[", $index, "].mKind"),
                Kind::U16,
                $at + 0x8,
            ),
            f(
                concat!("mLinkParam[", $index, "].mGroup"),
                Kind::U16,
                $at + 0xa,
            ),
            f(
                concat!("mLinkParam[", $index, "].mID"),
                Kind::U16,
                $at + 0xc,
            ),
            f(
                concat!("mLinkParam[", $index, "].mTransition"),
                Kind::U32,
                $at + 0x10,
            ),
            f(
                concat!("mLinkParam[", $index, "].mState"),
                Kind::U32,
                $at + 0x14,
            ),
            f(
                concat!("mLinkParam[", $index, "].mCamEvNo"),
                Kind::S32,
                $at + 0x18,
            ),
            f(
                concat!("mLinkParam[", $index, "].mrFSMCam"),
                Kind::U64,
                $at + 0x20,
            ),
        ]
    };
}

const CTRL_HEAD: &[Field] = &[
    f("mKeyItemNo", Kind::U32, 0x70),
    f("mIsQuest", Kind::Bool, 0x118),
    f("mQuestId", Kind::U32, 0x11c),
];
const CTRL_LINK0: &[Field] = &link!("0", 0x78);
const CTRL_LINK1: &[Field] = &link!("1", 0xa0);
const CTRL_LINK2: &[Field] = &link!("2", 0xc8);
const CTRL_LINK3: &[Field] = &link!("3", 0xf0);
const CTRL_TAIL: &[Field] = &[
    f("mAddGroupNo", Kind::S32, 0x120),
    f("mAddSubGroupNo", Kind::S32, 0x124),
];

const LEVER: &[Field] = &[
    f("mbReqLever", Kind::Bool, 0x6e),
    f("mCamEvNo", Kind::S32, 0x70),
    f("mFSMCamEv", Kind::U64, 0x78),
];

const RANGE: &[Field] = &[
    f("mRange", Kind::F32, 0x70),
    f("mGrp", Kind::U32, 0x74),
    f("mIsAll", Kind::Bool, 0x78),
    f("mIsOneTime", Kind::Bool, 0x79),
];

const TEXT: &[Field] = &[
    f("mTextNo", Kind::U32, 0x70),
    f("mTextQuestNo", Kind::U32, 0x74),
    f("mTextType", Kind::U32, 0x78),
];

/// `mNavOBB`: `MtOBB`'s matrix, four `readV4`s (each a vector and its `w`), then its extent.
const WALL: &[Field] = &[
    f("mWallType", Kind::U32, 0x70),
    f("mNavOBB.coord[0]", Kind::Vector3, 0x80),
    f("mNavOBB.coord[0].w", Kind::F32, 0x8c),
    f("mNavOBB.coord[1]", Kind::Vector3, 0x90),
    f("mNavOBB.coord[1].w", Kind::F32, 0x9c),
    f("mNavOBB.coord[2]", Kind::Vector3, 0xa0),
    f("mNavOBB.coord[2].w", Kind::F32, 0xac),
    f("mNavOBB.coord[3]", Kind::Vector3, 0xb0),
    f("mNavOBB.coord[3].w", Kind::F32, 0xbc),
    f("mNavOBB.extent", Kind::Vector3, 0xc0),
];

const DOOR: &[Field] = &[
    f("mbPRT", Kind::Bool, 0x6e),
    f("mPRTPos", Kind::Vector3, 0x70),
    f("mPRTScale", Kind::F32, 0x80),
    f("mTextType", Kind::U32, 0x84),
    f("mTextQuestNo", Kind::U32, 0x88),
    f("mTextNo", Kind::U32, 0x8c),
    f("mQuestID", Kind::U32, 0x90),
    f("mQuestFlag", Kind::U32, 0x68),
];

const BOWL_OF_LIFE: &[Field] = &[
    f("mbWaitBowlOfLife", Kind::Bool, 0x6e),
    f("mbFullBowlOfLife", Kind::Bool, 0x6f),
    f("mbSetEM", Kind::Bool, 0x70),
    f("mbInvisible", Kind::Bool, 0x71),
    f("mIsQuest", Kind::Bool, 0x72),
    f("mQuestId", Kind::U32, 0x74),
    f("mKind", Kind::U16, 0x78),
    f("mGroup", Kind::U16, 0x7a),
    f("mID", Kind::U16, 0x7c),
];

const BAD_STATUS: &[Field] = &[
    f("mBadRadius", Kind::F32, 0x70),
    f("mBadHeight", Kind::F32, 0x74),
    f("mBadPos", Kind::Vector3, 0x80),
    f("mBreakHitNum", Kind::U32, 0x90),
];

const OLD_DOOR: &[Field] = &[
    f("mIsQuest", Kind::Bool, 0x6e),
    f("mQuestId", Kind::U32, 0x70),
    f("mKind[0]", Kind::U16, 0x74),
    f("mGroup[0]", Kind::U16, 0x7a),
    f("mID[0]", Kind::U16, 0x80),
    f("mKind[1]", Kind::U16, 0x76),
    f("mGroup[1]", Kind::U16, 0x7c),
    f("mID[1]", Kind::U16, 0x82),
    f("mKind[2]", Kind::U16, 0x78),
    f("mGroup[2]", Kind::U16, 0x7e),
    f("mID[2]", Kind::U16, 0x84),
];

const ONE_WAY: &[Field] = &[
    f("mWarpPos[0]", Kind::Vector3, 0x80),
    f("mWarpPos[1]", Kind::Vector3, 0x90),
    f("mWarpPos[2]", Kind::Vector3, 0xa0),
    f("mWarpPos[3]", Kind::Vector3, 0xb0),
    f("mQuestID", Kind::U32, 0x70),
];

const fn one(name: &'static str, kind: Kind) -> [Field; 1] {
    [f(name, kind, 0x70)]
}

const LADDER: &[Field] = &one("mHeight", Kind::U32);
const BOARD: &[Field] = &one("mBoardID", Kind::U32);
const ELF_SW: &[Field] = &one("mPLCount", Kind::U32);
const FALL: &[Field] = &one("mFallHeight", Kind::F32);
const HAKURYUU: &[Field] = &one("mStoneLevel", Kind::U32);
const NAV: &[Field] = &one("mNavOBBExtent", Kind::Vector3);
const HEAL: &[Field] = &one("mHealType", Kind::U32);
const QUEST_ID: &[Field] = &one("mQuestID", Kind::U32);
const BREAK_HIT_NUM: &[Field] = &one("mBreakHitNum", Kind::U32);

const fn om(class: &'static str, segments: &'static [&'static [Field]]) -> SetInfoKind {
    SetInfoKind { class, segments }
}

/// `nLayout::SetInfoDtiTable`'s classes, each at its kind id.
pub static KINDS: [SetInfoKind; 27] = [
    om("cSetInfoOm", &[OM, COORD]),
    om("cSetInfoEnemy", &[ENEMY, COORD]),
    om("cSetInfoNpc", &[NPC, COORD]),
    om("cSetInfoGeneralPoint", &[COORD, GENERAL_POINT]),
    om("cSetInfoOmGather", &[GATHER, OM, COORD]),
    om("cSetInfoOmLadder", &[LADDER, OM, COORD]),
    om("cSetInfoOmWarp", &[WARP, OM, COORD]),
    om("cSetInfoOmTreasureBox", &[GATHER, OM, COORD]),
    om("cSetInfoOmBoard", &[BOARD, OM, COORD]),
    om(
        "cSetInfoOmCtrl",
        &[
            CTRL_HEAD, CTRL_LINK0, CTRL_LINK1, CTRL_LINK2, CTRL_LINK3, CTRL_TAIL, OM, COORD,
        ],
    ),
    om("cSetInfoOmElfSW", &[ELF_SW, OM, COORD]),
    om("cSetInfoOmFall", &[FALL, OM, COORD]),
    om("cSetInfoOmLever", &[LEVER, OM, COORD]),
    om("cSetInfoOmRange", &[RANGE, OM, COORD]),
    om("cSetInfoOmText", &[TEXT, OM, COORD]),
    om("cSetInfoOmWall", &[WALL, OM, COORD]),
    om("cSetInfoOmHakuryuu", &[HAKURYUU, OM, COORD]),
    om("cSetInfoOmDoor", &[DOOR, OM, COORD]),
    om("cSetInfoOmBowlOfLife", &[BOWL_OF_LIFE, OM, COORD]),
    om("cSetInfoOmNav", &[NAV, OM, COORD]),
    om("cSetInfoOmHeal", &[HEAL, OM, COORD]),
    om("cSetInfoOmBadStatus", &[BAD_STATUS, OM, COORD]),
    om("cSetInfoOmBlock", &[QUEST_ID, OM, COORD]),
    om("cSetInfoOmEx", &[QUEST_ID, OM, COORD]),
    om("cSetInfoOmOldDoor", &[OLD_DOOR, OM, COORD]),
    om("cSetInfoOmOneWay", &[ONE_WAY, OM, COORD]),
    om("cSetInfoOmBreakTarget", &[BREAK_HIT_NUM, OM, COORD]),
];

/// A kind past `SetInfoDtiTable`'s classes, which fails the load.
pub const UNKNOWN_KIND: Error = Error::Invalid {
    what: "the set-info kind",
    why: "it is not one of nLayout::SetInfoDtiTable's 27 classes",
};

fn kind_of(kind: u32) -> Option<&'static SetInfoKind> {
    KINDS.get(usize::try_from(kind).ok()?)
}

impl StageLayout {
    /// Reads a `.lot` file; both layouts are the same bytes.
    fn read_file(bytes: &[u8], _layout: Layout) -> Result<Self, Error> {
        let mut reader = Reader::new(bytes);
        let magic = reader.u32("the magic")?;
        expect("the magic", 0, magic.into(), MAGIC.into())?;
        let version = reader.u32("the version")?;
        expect("the version", 4, version.into(), VERSION.into())?;
        let mut need_nums = [0; NEED_NUMS];
        for need in &mut need_nums {
            *need = reader.u32("mSetInfoNeedNums")?;
        }
        let count = reader.u32("the record count")?;
        let mut records = Vec::new();
        for _ in 0..count {
            let id = i32::from_le_bytes(reader.u32("SetInfo::mID")?.to_le_bytes());
            let kind = reader.u32("the set-info kind")?;
            let class = kind_of(kind).ok_or(UNKNOWN_KIND)?;
            let mut values = Vec::new();
            for segment in class.segments {
                values.extend(read_record(segment, &mut reader)?);
            }
            records.push(SetInfo { id, kind, values });
        }
        reader.finish()?;
        Ok(Self { need_nums, records })
    }

    /// Writes the file; both layouts are the same bytes.
    fn write_file(&self, _layout: Layout) -> Result<Vec<u8>, Error> {
        let mut writer = Writer::default();
        writer.u32(MAGIC);
        writer.u32(VERSION);
        self.need_nums.iter().for_each(|need| writer.u32(*need));
        writer.u32(Writer::len32(self.records.len(), "the record count")?);
        for record in &self.records {
            let class = kind_of(record.kind).ok_or(UNKNOWN_KIND)?;
            writer.bytes.extend_from_slice(&record.id.to_le_bytes());
            writer.u32(record.kind);
            let mut values = record.values.as_slice();
            for segment in class.segments {
                let (head, rest) =
                    values
                        .split_at_checked(segment.len())
                        .ok_or(Error::Invalid {
                            what: "a set-info record",
                            why: "its values are not its class's fields",
                        })?;
                write_record(head, segment, &mut writer)?;
                values = rest;
            }
            if !values.is_empty() {
                return Err(Error::Invalid {
                    what: "a set-info record",
                    why: "it has more values than its class's fields",
                });
            }
        }
        Ok(writer.bytes)
    }

    /// The field table: the header and each class's reads, in order (`offset` is the read's
    /// place where every read before it has a fixed width).
    fn fields(_layout: Layout) -> Vec<FieldRow> {
        let mut rows = vec![
            header_row("magic", "u32", 0, 4),
            header_row("version", "u32", 4, 4),
            header_row("mSetInfoNeedNums", "u32[22]", 8, 4 * NEED_NUMS),
            header_row("count", "u32", 0x60, 4),
            header_row("SetInfo::mID", "s32", 0, 4),
            header_row("SetInfo::kind", "s32", 4, 4),
        ];
        for class in &KINDS {
            let mut at = Some(0);
            for field in class.fields() {
                let width = field.kind.width();
                rows.push(FieldRow {
                    record: class.class,
                    name: field.name,
                    kind: field.kind.name(),
                    offset: at,
                    width,
                    member_offset: field.member_offset,
                });
                at = at.zip(width).map(|(at, width)| at + width);
            }
        }
        rows
    }
}

const fn header_row(
    name: &'static str,
    kind: &'static str,
    offset: usize,
    width: usize,
) -> FieldRow {
    FieldRow {
        record: "rLayout",
        name,
        kind,
        offset: Some(offset),
        width: Some(width),
        member_offset: None,
    }
}

#[cfg(test)]
mod tests;

impl Resource for StageLayout {
    const CLASS: &'static str = "rLayout";
    const EXTENSION: &'static str = "lot";
    const PS4: Ps4Route = Ps4Route::Same;
    const SEASON2_VERSION: Option<u32> = Some(VERSION);

    fn parse(bytes: &[u8], ctx: Ctx) -> Result<Parsed<Self>, Error> {
        Ok(Parsed::whole(Self::read_file(bytes, ctx.layout)?, bytes))
    }

    fn emit(&self, ctx: Ctx) -> Result<Vec<u8>, Error> {
        self.write_file(ctx.layout)
    }
}

impl FieldTable for StageLayout {
    fn field_table(layout: Layout) -> Vec<FieldRow> {
        Self::fields(layout)
    }
}
