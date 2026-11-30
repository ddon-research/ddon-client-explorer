//! Which class reads which file: a loose file's extension names its class (`getExt()`), and
//! the class its format.

use crate::collision::Collision;
use crate::effect_anim::EffectAnim;
use crate::effect_list::EffectList;
use crate::effect_provider::EffectProvider;
use crate::gui_message::GuiMessage;
use crate::material::Material;
use crate::model::ModelFile;
use crate::montage::ModelMontage;
use crate::motion_list::MotionList;
use crate::msg_set::MsgSet;
use crate::obj_collision::ObjCollision;
use crate::quest_text::QuestText;
use crate::render_target::RenderTarget;
use crate::scheduler::Scheduler;
use crate::sound_bank::SoundBank;
use crate::sound_request::SoundRequest;
use crate::stage_layout::StageLayout;
use crate::stream_request::SoundStreamRequest;
use crate::tbl2::{self, Tbl2Class};
use crate::texture::Texture;
use crate::wave::Wave;
use crate::xfs::Xfs;
use crate::zone::Zone;
use crate::{Error, FieldRow, Layout};
use serde::{Deserialize, Serialize};

/// A class whose files are standalone XFS, by the format census
/// (`resources/format-census.txt`'s `differs: 32-bit XFS` lines, m2-plan §1.8). rZone, the
/// census's 22nd, holds its databases inside a container of its own and is [`crate::zone`]'s.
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
    /// A class with a module of its own (E3's batches).
    Single(Single),
}

/// The classes with a module of their own, each its format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Single {
    /// rSoundSourceMSADPCM, RIFF WAVE ([`crate::wave`]).
    Wave,
    /// rEffectAnim ([`crate::effect_anim`]).
    EffectAnim,
    /// rGUIMessage ([`crate::gui_message`]).
    GuiMessage,
    /// rMsgSet ([`crate::msg_set`]).
    MsgSet,
    /// rSoundBank ([`crate::sound_bank`]).
    SoundBank,
    /// rSoundRequest ([`crate::sound_request`]).
    SoundRequest,
    /// rSoundStreamRequest ([`crate::stream_request`]).
    StreamRequest,
    /// rEffectList ([`crate::effect_list`]).
    EffectList,
    /// rCollision ([`crate::collision`]).
    Collision,
    /// rRenderTargetTexture ([`crate::render_target`]).
    RenderTarget,
    /// rQuestTextData ([`crate::quest_text`]).
    QuestText,
    /// rModel ([`crate::model`]).
    Model,
    /// rLayout ([`crate::stage_layout`]).
    StageLayout,
    /// rMaterial ([`crate::material`]).
    Material,
    /// rScheduler ([`crate::scheduler`]).
    Scheduler,
    /// rObjCollision ([`crate::obj_collision`]).
    ObjCollision,
    /// rEffectProvider ([`crate::effect_provider`]).
    EffectProvider,
    /// rDDOModelMontage ([`crate::montage`]).
    ModelMontage,
    /// rMotionList ([`crate::motion_list`]).
    MotionList,
    /// rZone ([`crate::zone`]).
    Zone,
}

impl Single {
    /// Every one, in a fixed order.
    pub const ALL: [Self; 20] = [
        Self::Wave,
        Self::EffectAnim,
        Self::GuiMessage,
        Self::MsgSet,
        Self::SoundBank,
        Self::SoundRequest,
        Self::StreamRequest,
        Self::EffectList,
        Self::Collision,
        Self::RenderTarget,
        Self::QuestText,
        Self::Model,
        Self::StageLayout,
        Self::Material,
        Self::Scheduler,
        Self::ObjCollision,
        Self::EffectProvider,
        Self::ModelMontage,
        Self::MotionList,
        Self::Zone,
    ];

    /// The resource class's name.
    pub const fn class(self) -> &'static str {
        match self {
            Self::Wave => "rSoundSourceMSADPCM",
            Self::EffectAnim => "rEffectAnim",
            Self::GuiMessage => "rGUIMessage",
            Self::MsgSet => "rMsgSet",
            Self::SoundBank => "rSoundBank",
            Self::SoundRequest => "rSoundRequest",
            Self::StreamRequest => "rSoundStreamRequest",
            Self::EffectList => "rEffectList",
            Self::Collision => "rCollision",
            Self::RenderTarget => "rRenderTargetTexture",
            Self::QuestText => "rQuestTextData",
            Self::Model => "rModel",
            Self::StageLayout => "rLayout",
            Self::Material => "rMaterial",
            Self::Scheduler => "rScheduler",
            Self::ObjCollision => "rObjCollision",
            Self::EffectProvider => "rEffectProvider",
            Self::ModelMontage => "rDDOModelMontage",
            Self::MotionList => "rMotionList",
            Self::Zone => "rZone",
        }
    }

    /// Its files' extension (`getExt()`, or the archives' for a PC-only class).
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Wave => "xsew",
            Self::EffectAnim => "ean",
            Self::GuiMessage => "gmd",
            Self::MsgSet => "mss",
            Self::SoundBank => "sbkr",
            Self::SoundRequest => "srqr",
            Self::StreamRequest => "stqr",
            Self::EffectList => "efl",
            Self::Collision => "sbc",
            Self::RenderTarget => "rtex",
            Self::QuestText => "qtd",
            Self::Model => "mod",
            Self::StageLayout => "lot",
            Self::Material => "mrl",
            Self::Scheduler => "sdl",
            Self::ObjCollision => "col",
            Self::EffectProvider => "epv",
            Self::ModelMontage => "dmt",
            Self::MotionList => "lmt",
            Self::Zone => "zon",
        }
    }

    /// Whether its PS4 layout differs from the PC's, so a file converts between them.
    pub const fn widths_differ(self) -> bool {
        matches!(
            self,
            Self::GuiMessage
                | Self::SoundBank
                | Self::SoundRequest
                | Self::StreamRequest
                | Self::Collision
                | Self::Model
                | Self::Material
                | Self::Scheduler
                | Self::ModelMontage
                | Self::MotionList
        )
    }

    /// Reads `bytes`, a file of this class, in `layout`.
    pub fn read(self, bytes: &[u8], layout: Layout) -> Result<Model, Error> {
        Ok(match self {
            Self::Wave => Model::Wave(Wave::read(bytes, layout)?),
            Self::EffectAnim => Model::EffectAnim(EffectAnim::read(bytes, layout)?),
            Self::GuiMessage => Model::GuiMessage(GuiMessage::read(bytes, layout)?),
            Self::MsgSet => Model::MsgSet(MsgSet::read(bytes, layout)?),
            Self::SoundBank => Model::SoundBank(SoundBank::read(bytes, layout)?),
            Self::SoundRequest => Model::SoundRequest(SoundRequest::read(bytes, layout)?),
            Self::StreamRequest => Model::StreamRequest(SoundStreamRequest::read(bytes, layout)?),
            Self::EffectList => Model::EffectList(EffectList::read(bytes, layout)?),
            Self::Collision => Model::Collision(Collision::read(bytes, layout)?),
            Self::RenderTarget => Model::RenderTarget(RenderTarget::read(bytes, layout)?),
            Self::QuestText => Model::QuestText(QuestText::read(bytes, layout)?),
            Self::Model => Model::Model(ModelFile::read(bytes, layout)?),
            Self::StageLayout => Model::StageLayout(StageLayout::read(bytes, layout)?),
            Self::Material => Model::Material(Material::read(bytes, layout)?),
            Self::Scheduler => Model::Scheduler(Scheduler::read(bytes, layout)?),
            Self::ObjCollision => Model::ObjCollision(ObjCollision::read(bytes, layout)?),
            Self::EffectProvider => Model::EffectProvider(EffectProvider::read(bytes, layout)?),
            Self::ModelMontage => Model::ModelMontage(ModelMontage::read(bytes, layout)?),
            Self::MotionList => Model::MotionList(MotionList::read(bytes, layout)?),
            Self::Zone => Model::Zone(Zone::read(bytes, layout)?),
        })
    }

    /// Reads `bytes` in `from` and writes the model in `to`.
    pub fn convert(self, bytes: &[u8], from: Layout, to: Layout) -> Result<Vec<u8>, Error> {
        self.read(bytes, from)?.write(to)
    }

    /// Its field table in `layout`, `None` for a class whose module has none yet.
    pub fn field_table(self, layout: Layout) -> Option<Vec<FieldRow>> {
        Some(match self {
            Self::Wave => Wave::field_table(layout),
            Self::EffectAnim => EffectAnim::field_table(layout),
            Self::GuiMessage => GuiMessage::field_table(layout),
            Self::MsgSet => MsgSet::field_table(layout),
            Self::SoundBank => SoundBank::field_table(layout),
            Self::SoundRequest => SoundRequest::field_table(layout),
            Self::EffectList => EffectList::field_table(layout),
            Self::Collision => Collision::field_table(layout),
            Self::RenderTarget => RenderTarget::field_table(layout),
            Self::QuestText => QuestText::field_table(layout),
            Self::Model => ModelFile::field_table(layout),
            Self::StageLayout => StageLayout::field_table(layout),
            Self::Material => Material::field_table(layout),
            Self::Scheduler => Scheduler::field_table(layout),
            Self::ObjCollision => ObjCollision::field_table(layout),
            Self::EffectProvider => EffectProvider::field_table(layout),
            Self::ModelMontage => ModelMontage::field_table(layout),
            Self::MotionList => MotionList::field_table(layout),
            Self::Zone => Zone::field_table(layout),
            Self::StreamRequest => return None,
        })
    }
}

/// A file of a [`Single`] class, read: its model under the module's name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Model {
    Wave(Wave),
    EffectAnim(EffectAnim),
    GuiMessage(GuiMessage),
    MsgSet(MsgSet),
    SoundBank(SoundBank),
    SoundRequest(SoundRequest),
    StreamRequest(SoundStreamRequest),
    EffectList(EffectList),
    Collision(Collision),
    RenderTarget(RenderTarget),
    QuestText(QuestText),
    Model(ModelFile),
    StageLayout(StageLayout),
    Material(Material),
    Scheduler(Scheduler),
    ObjCollision(ObjCollision),
    EffectProvider(EffectProvider),
    ModelMontage(ModelMontage),
    MotionList(MotionList),
    Zone(Zone),
}

impl Model {
    /// The class the model is a file of.
    pub const fn single(&self) -> Single {
        match self {
            Self::Wave(_) => Single::Wave,
            Self::EffectAnim(_) => Single::EffectAnim,
            Self::GuiMessage(_) => Single::GuiMessage,
            Self::MsgSet(_) => Single::MsgSet,
            Self::SoundBank(_) => Single::SoundBank,
            Self::SoundRequest(_) => Single::SoundRequest,
            Self::StreamRequest(_) => Single::StreamRequest,
            Self::EffectList(_) => Single::EffectList,
            Self::Collision(_) => Single::Collision,
            Self::RenderTarget(_) => Single::RenderTarget,
            Self::QuestText(_) => Single::QuestText,
            Self::Model(_) => Single::Model,
            Self::StageLayout(_) => Single::StageLayout,
            Self::Material(_) => Single::Material,
            Self::Scheduler(_) => Single::Scheduler,
            Self::ObjCollision(_) => Single::ObjCollision,
            Self::EffectProvider(_) => Single::EffectProvider,
            Self::ModelMontage(_) => Single::ModelMontage,
            Self::MotionList(_) => Single::MotionList,
            Self::Zone(_) => Single::Zone,
        }
    }

    /// Writes the file in `layout`.
    pub fn write(&self, layout: Layout) -> Result<Vec<u8>, Error> {
        match self {
            Self::Wave(model) => model.write(layout),
            Self::EffectAnim(model) => model.write(layout),
            Self::GuiMessage(model) => model.write(layout),
            Self::MsgSet(model) => model.write(layout),
            Self::SoundBank(model) => model.write(layout),
            Self::SoundRequest(model) => model.write(layout),
            Self::StreamRequest(model) => model.write(layout),
            Self::EffectList(model) => model.write(layout),
            Self::Collision(model) => model.write(layout),
            Self::RenderTarget(model) => model.write(layout),
            Self::QuestText(model) => model.write(layout),
            Self::Model(model) => model.write(layout),
            Self::StageLayout(model) => model.write(layout),
            Self::Material(model) => model.write(layout),
            Self::Scheduler(model) => model.write(layout),
            Self::ObjCollision(model) => model.write(layout),
            Self::EffectProvider(model) => model.write(layout),
            Self::ModelMontage(model) => model.write(layout),
            Self::MotionList(model) => model.write(layout),
            Self::Zone(model) => model.write(layout),
        }
    }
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
            .or_else(|| {
                let mut singles = Single::ALL.into_iter();
                singles
                    .find(|single| single.extension() == extension)
                    .map(Self::Single)
            })
    }

    /// Every class, the tables first, each family in its list's order, then rTexture and the
    /// classes with a module of their own.
    pub fn all() -> impl Iterator<Item = Self> {
        let tables = tbl2::CLASSES.iter().map(Self::Tbl2);
        let xfs = XFS_CLASSES.iter().map(Self::Xfs);
        let singles = Single::ALL.into_iter().map(Self::Single);
        tables.chain(xfs).chain([Self::Texture]).chain(singles)
    }

    /// The resource class's name.
    pub const fn class(self) -> &'static str {
        match self {
            Self::Tbl2(class) => class.class,
            Self::Xfs(class) => class.class,
            Self::Texture => "rTexture",
            Self::Single(single) => single.class(),
        }
    }

    /// The format's name in reports.
    pub const fn family(self) -> &'static str {
        match self {
            Self::Tbl2(_) => "rTbl2",
            Self::Xfs(_) => "XFS",
            Self::Texture => "texture",
            Self::Single(_) => "class",
        }
    }

    /// The class's field table in `layout`: its records' fields in the order the file holds
    /// them (an XFS class's is the container's, since each file carries its own classes);
    /// `None` for a class whose module has none yet.
    pub fn field_table(self, layout: Layout) -> Option<Vec<FieldRow>> {
        match self {
            Self::Tbl2(class) => Some(class.field_table(layout)),
            Self::Xfs(_) => Some(Xfs::field_table(layout)),
            Self::Texture => Some(Texture::field_table(layout)),
            Self::Single(single) => single.field_table(layout),
        }
    }

    /// Reads `bytes` in `layout` and writes the model back in the same layout: the bytes a
    /// round trip gives, for the caller to compare.
    pub fn round_trip(self, bytes: &[u8], layout: Layout) -> Result<Vec<u8>, Error> {
        match self {
            Self::Tbl2(class) => class.write(&class.read(bytes, layout)?, layout),
            Self::Xfs(_) => Xfs::read(bytes, layout)?.write(layout),
            Self::Texture => Texture::read(bytes, layout)?.write(layout),
            Self::Single(single) => single.read(bytes, layout)?.write(layout),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Format, Single, XFS_CLASSES};
    use crate::tbl2::{self, Table, Value};
    use crate::xfs::{Class, Xfs};
    use crate::{Error, Layout};
    use rstest::rstest;

    #[rstest]
    #[case::a_table("acv", Some(("rAchievement", "rTbl2")))]
    #[case::an_xfs_class("fsm", Some(("rAIFSM", "XFS")))]
    #[case::the_last_xfs_class("tde", Some(("rTexDetailEdit", "XFS")))]
    #[case::a_texture("tex", Some(("rTexture", "texture")))]
    #[case::a_wave("xsew", Some(("rSoundSourceMSADPCM", "class")))]
    #[case::the_last_single_class("mss", Some(("rMsgSet", "class")))]
    #[case::a_class_without_a_source("gpl", None)]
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
        let expected = tbl2::CLASSES.len() + XFS_CLASSES.len() + 1 + Single::ALL.len();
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
