//! Which class reads which file: every class this crate reads, as a [`ClassInfo`] (its name,
//! extension, family, PS4 route and season 2 version), found by extension or by name. The
//! classes with a module of their own are listed once, in `resources!`'s table, which gives
//! their [`AnyResource`] and the dispatch to each class's [`Resource`] read and write.

use crate::core::{Family, FieldTable, Ps4Route, Resource, VersionStatus, version16};
use crate::xfs::{self, Xfs};
use crate::{Error, FieldRow, Layout};
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

/// A class whose files are standalone XFS. rZone holds its databases inside a container of its
/// own and is [`crate::zone`]'s.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct XfsClass {
    pub class: &'static str,
    pub extension: &'static str,
}

/// The standalone XFS classes and their extensions.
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

/// A class this crate reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ClassInfo {
    /// The resource class's name.
    pub class: &'static str,
    /// Its files' extension, without the dot.
    pub extension: &'static str,
    /// Its format family.
    pub family: Family,
    /// How its PS4 files relate to its PC files.
    pub ps4: Ps4Route,
    /// The version the season 2 build loads, `None` for a format without a version.
    pub season2_version: Option<u32>,
    /// What reads it.
    #[serde(skip)]
    pub kind: Kind,
}

/// What reads a class's files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The XFS reader, which every standalone XFS class shares.
    Xfs,
    /// The class's own [`Resource`].
    Resource(ResourceId),
}

/// The classes with a module of their own, one line each: the variant and its model type,
/// which is a [`Resource`] with a [`FieldTable`].
macro_rules! resources {
    ($($variant:ident($ty:ty);)*) => {
        /// A class with its own [`Resource`].
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum ResourceId {
            $($variant,)*
        }

        /// A file of a class with its own [`Resource`], read: its model under the class's
        /// variant.
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum AnyResource {
            $($variant($ty),)*
        }

        impl ResourceId {
            /// Every one, in the table's order.
            pub const ALL: &[Self] = &[$(Self::$variant,)*];

            /// Its class.
            pub const fn info(self) -> ClassInfo {
                match self {
                    $(Self::$variant => ClassInfo::of::<$ty>(self),)*
                }
            }

            /// Reads `bytes`, a file of this class, in `layout`.
            pub fn read(self, bytes: &[u8], layout: Layout) -> Result<AnyResource, Error> {
                match self {
                    $(Self::$variant => {
                        <$ty as Resource>::read(bytes, layout).map(AnyResource::$variant)
                    })*
                }
            }

            /// Its field table in `layout`.
            pub fn field_table(self, layout: Layout) -> Vec<FieldRow> {
                match self {
                    $(Self::$variant => <$ty as FieldTable>::field_table(layout),)*
                }
            }
        }

        impl AnyResource {
            /// The class the model is a file of.
            pub const fn id(&self) -> ResourceId {
                match self {
                    $(Self::$variant(_) => ResourceId::$variant,)*
                }
            }

            /// Writes the file in `layout`.
            pub fn write(&self, layout: Layout) -> Result<Vec<u8>, Error> {
                match self {
                    $(Self::$variant(model) => model.write(layout),)*
                }
            }

            /// The file's version against the season 2 build's.
            pub fn version_status(&self) -> VersionStatus {
                match self {
                    $(Self::$variant(model) => model.version_status(),)*
                }
            }
        }
    };
}

crate::tbl2::with_tables! {
    Texture(crate::texture::Texture);
    Wave(crate::wave::Wave);
    EffectAnim(crate::effect_anim::EffectAnim);
    GuiMessage(crate::gui_message::GuiMessage);
    MsgSet(crate::msg_set::MsgSet);
    SoundBank(crate::sound_bank::SoundBank);
    SoundRequest(crate::sound_request::SoundRequest);
    StreamRequest(crate::stream_request::SoundStreamRequest);
    EffectList(crate::effect_list::EffectList);
    Collision(crate::collision::Collision);
    RenderTarget(crate::render_target::RenderTarget);
    QuestText(crate::quest_text::QuestText);
    Model(crate::model::ModelFile);
    StageLayout(crate::stage_layout::StageLayout);
    Material(crate::material::Material);
    Scheduler(crate::scheduler::Scheduler);
    ObjCollision(crate::obj_collision::ObjCollision);
    EffectProvider(crate::effect_provider::EffectProvider);
    ModelMontage(crate::montage::ModelMontage);
    MotionList(crate::motion_list::MotionList);
    Zone(crate::zone::Zone);
}

impl AnyResource {
    /// The resource class's name.
    pub const fn class(&self) -> &'static str {
        self.id().info().class
    }
}

/// Every class, the tables first, then the standalone XFS classes, then the other classes with
/// their own [`Resource`], each in its list's order.
static ALL: LazyLock<Vec<ClassInfo>> = LazyLock::new(|| {
    let xfs = XFS_CLASSES.iter().map(|class| ClassInfo {
        class: class.class,
        extension: class.extension,
        family: Family::Xfs,
        ps4: Ps4Route::Direct,
        season2_version: Some(version16(xfs::MAJOR_VERSION)),
        kind: Kind::Xfs,
    });
    let (tables, resources): (Vec<_>, Vec<_>) = ResourceId::ALL
        .iter()
        .map(|id| id.info())
        .partition(|info| info.family == Family::Tbl2);
    tables.into_iter().chain(xfs).chain(resources).collect()
});

/// Every class this crate reads.
pub fn all() -> &'static [ClassInfo] {
    &ALL
}

/// The class whose files have `extension` (without the dot), if this crate reads it.
pub fn by_extension(extension: &str) -> Option<&'static ClassInfo> {
    all().iter().find(|info| info.extension == extension)
}

/// The class named `class`, if this crate reads it.
pub fn by_class(class: &str) -> Option<&'static ClassInfo> {
    all().iter().find(|info| info.class == class)
}

impl ClassInfo {
    /// The class of `R`, read by its own [`Resource`] as `id`.
    const fn of<R: Resource>(id: ResourceId) -> Self {
        Self {
            class: R::CLASS,
            extension: R::EXTENSION,
            family: R::FAMILY,
            ps4: R::PS4,
            season2_version: R::SEASON2_VERSION,
            kind: Kind::Resource(id),
        }
    }

    /// Reads `bytes` in `layout` and writes the model back in the same layout: the bytes a
    /// round trip gives, for the caller to compare.
    pub fn round_trip(&self, bytes: &[u8], layout: Layout) -> Result<Vec<u8>, Error> {
        self.convert(bytes, layout, layout)
    }

    /// Reads `bytes` in `from` and writes the model in `to`.
    pub fn convert(&self, bytes: &[u8], from: Layout, to: Layout) -> Result<Vec<u8>, Error> {
        match self.kind {
            Kind::Xfs => Xfs::read(bytes, from)?.write(to),
            Kind::Resource(id) => id.read(bytes, from)?.write(to),
        }
    }

    /// The class's field table in `layout`: its records' fields in the order the file holds
    /// them (an XFS class's is the container's, since each file carries its own classes).
    pub fn field_table(&self, layout: Layout) -> Vec<FieldRow> {
        match self.kind {
            Kind::Xfs => Xfs::field_table(layout),
            Kind::Resource(id) => id.field_table(layout),
        }
    }
}
