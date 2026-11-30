//! Which class reads which file: a loose file's extension names its class (`getExt()`), and
//! the class its format.

use crate::tbl2::{self, Tbl2Class};
use crate::texture::Texture;
use crate::wave::{self, Wave};
use crate::xfs::Xfs;
use crate::{Error, Layout};
use serde::Serialize;

/// A class whose files are standalone XFS, by the format census
/// (`resources/format-census.txt`'s `differs: 32-bit XFS` lines, m2-plan §1.8). rZone, the
/// census's 22nd, holds its databases inside a container of its own and is E3's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct XfsClass {
    pub class: &'static str,
    pub extension: &'static str,
}

/// The standalone XFS classes and their extensions (the census's evidence column).
pub static XFS_CLASSES: &[XfsClass] = &[
    xfs("rAIFSM", "fsm"),
    xfs("rBowActParamList", "bap"),
    xfs("rCameraParamList", "cpl"),
    xfs("rCameraQuakeList", "cql"),
    xfs("rCnsIK", "ik"),
    xfs("rFullbodyIKHuman2", "fbik_human2"),
    xfs("rLoadingParam", "ldp"),
    xfs("rOccluderEx", "oce"),
    xfs("rOmKey", "omk"),
    xfs("rOutlineParamList", "olp"),
    xfs("rQuestList", "qst"),
    xfs("rScenario", "sce"),
    xfs("rShlParamList", "shl"),
    xfs("rSoundAttributeSe", "aser"),
    xfs("rSoundMotionSe", "mser"),
    xfs("rSoundSequenceSe", "ssqr"),
    xfs("rSoundSubMixerSet", "sms"),
    xfs("rStartPos", "stp"),
    xfs("rTblMenuComm", "tmc"),
    xfs("rTblMenuOption", "tmo"),
    xfs("rTexDetailEdit", "tde"),
];

const fn xfs(class: &'static str, extension: &'static str) -> XfsClass {
    XfsClass { class, extension }
}

/// A class this crate reads, with its format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Tbl2(&'static Tbl2Class),
    Xfs(&'static XfsClass),
    /// rTexture, MT's texture container ([`crate::texture`]).
    Texture,
    /// rSoundSourceMSADPCM, the PC client's RIFF WAVE files ([`crate::wave`]).
    Wave,
}

/// rTexture's extension.
pub const TEXTURE_EXTENSION: &str = "tex";

impl Format {
    /// The class whose files have `extension` (without the dot), if this crate reads it.
    pub fn by_extension(extension: &str) -> Option<Self> {
        let xfs = XFS_CLASSES
            .iter()
            .find(|class| class.extension == extension);
        tbl2::by_extension(extension)
            .map(Self::Tbl2)
            .or_else(|| xfs.map(Self::Xfs))
            .or_else(|| (extension == TEXTURE_EXTENSION).then_some(Self::Texture))
            .or_else(|| (extension == wave::EXTENSION).then_some(Self::Wave))
    }

    /// Every class, the tables first, each family in its list's order, then rTexture and
    /// rSoundSourceMSADPCM.
    pub fn all() -> impl Iterator<Item = Self> {
        let tables = tbl2::CLASSES.iter().map(Self::Tbl2);
        let xfs = XFS_CLASSES.iter().map(Self::Xfs);
        tables.chain(xfs).chain([Self::Texture, Self::Wave])
    }

    /// The resource class's name.
    pub const fn class(self) -> &'static str {
        match self {
            Self::Tbl2(class) => class.class,
            Self::Xfs(class) => class.class,
            Self::Texture => "rTexture",
            Self::Wave => "rSoundSourceMSADPCM",
        }
    }

    /// The format's name in reports.
    pub const fn family(self) -> &'static str {
        match self {
            Self::Tbl2(_) => "rTbl2",
            Self::Xfs(_) => "XFS",
            Self::Texture => "texture",
            Self::Wave => "wave",
        }
    }

    /// Reads `bytes` in `layout` and writes the model back in the same layout: the bytes a
    /// round trip gives, for the caller to compare.
    pub fn round_trip(self, bytes: &[u8], layout: Layout) -> Result<Vec<u8>, Error> {
        match self {
            Self::Tbl2(class) => class.write(&class.read(bytes, layout)?, layout),
            Self::Xfs(_) => Xfs::read(bytes, layout)?.write(layout),
            Self::Texture => Texture::read(bytes, layout)?.write(layout),
            Self::Wave => Wave::read(bytes, layout)?.write(layout),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Format, XFS_CLASSES};
    use crate::tbl2::{self, Table, Value};
    use crate::xfs::{Class, Xfs};
    use crate::{Error, Layout};
    use rstest::rstest;

    #[rstest]
    #[case::a_table("acv", Some(("rAchievement", "rTbl2")))]
    #[case::an_xfs_class("fsm", Some(("rAIFSM", "XFS")))]
    #[case::the_last_xfs_class("tde", Some(("rTexDetailEdit", "XFS")))]
    #[case::a_texture("tex", Some(("rTexture", "texture")))]
    #[case::a_wave("xsew", Some(("rSoundSourceMSADPCM", "wave")))]
    #[case::a_container_class("zon", None)]
    #[case::unknown("arc", None)]
    #[case::empty("", None)]
    fn an_extension_names_its_class_and_format(
        #[case] extension: &str,
        #[case] expected: Option<(&str, &str)>,
    ) {
        let found = Format::by_extension(extension);
        assert_eq!(
            found.map(|format| (format.class(), format.family())),
            expected
        );
    }

    #[test]
    fn every_class_is_listed_once() {
        let mut classes: Vec<_> = Format::all().map(Format::class).collect();
        let expected = tbl2::CLASSES.len() + XFS_CLASSES.len() + 2;
        assert_eq!(classes.len(), expected);
        classes.sort_unstable();
        classes.dedup();
        assert_eq!(classes.len(), expected);
    }

    #[rstest]
    #[case::pc(Layout::Pc)]
    #[case::ps4(Layout::Ps4)]
    fn a_file_round_trips_through_its_format(#[case] layout: Layout) {
        let table = Format::by_extension("ajp").expect("rAdjustParam");
        let Format::Tbl2(class) = table else {
            unreachable!("ajp is a table")
        };
        let records = vec![vec![Value::F32(0.5)], vec![Value::F32(2.0)]];
        let bytes = class
            .write(
                &Table {
                    head: vec![],
                    records,
                },
                layout,
            )
            .expect("writes");
        assert_eq!(table.round_trip(&bytes, layout), Ok(bytes));
        let xfs = Xfs {
            minor_version: 1,
            max_object_id: 0,
            reserved: 0,
            objects: vec![],
            root: Class::Null { inst: false, id: 0 },
        };
        let bytes = xfs.write(layout).expect("writes");
        let format = Format::by_extension("qst").expect("rQuestList");
        assert_eq!(format.round_trip(&bytes, layout), Ok(bytes));
        let refused = format.round_trip(&[], layout);
        assert_eq!(
            refused,
            Err(Error::Truncated {
                what: "the magic",
                at: 0
            })
        );
    }
}
