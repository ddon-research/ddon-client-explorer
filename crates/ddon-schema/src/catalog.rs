//! Which class reads which file: every class this crate reads, as a [`ClassInfo`] (its name,
//! extension, family, PS4 route and season 2 version), found by extension or by name. The
//! classes with a module of their own are listed once, in `resources!`'s table, which gives
//! their [`AnyResource`] and the dispatch to each class's [`Resource`] read and write.

use crate::core::{Family, FieldTable, Ps4Route, Resource, VersionStatus};
use crate::{Error, FieldRow, Layout};
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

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
    /// The class's own [`Resource`].
    Resource(ResourceId),
}

/// One dispatch arm's field table: `table` for a class with one, `none` for one without.
macro_rules! field_table {
    (table, $ty:ty, $layout:expr) => {
        Some(<$ty as FieldTable>::field_table($layout))
    };
    (none, $ty:ty, $layout:expr) => {
        None
    };
}

/// The classes with a module of their own, one line each: the variant, its model type, and
/// whether it has a field table (`table`) or not yet (`none`).
macro_rules! resources {
    ($($variant:ident($ty:ty) $fields:ident;)*) => {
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

            /// Its field table in `layout`, `None` for a class that has none yet.
            pub fn field_table(self, layout: Layout) -> Option<Vec<FieldRow>> {
                match self {
                    $(Self::$variant => field_table!($fields, $ty, layout),)*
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
    Texture(crate::texture::Texture) table;
    Wave(crate::wave::Wave) table;
    OggVorbis(crate::sound_source_ogg::OggVorbis) table;
    EffectAnim(crate::effect_anim::EffectAnim) table;
    GuiMessage(crate::gui_message::GuiMessage) table;
    MsgSet(crate::msg_set::MsgSet) table;
    SoundBank(crate::sound_bank::SoundBank) table;
    SoundRequest(crate::sound_request::SoundRequest) table;
    StreamRequest(crate::stream_request::SoundStreamRequest) table;
    EffectList(crate::effect_list::EffectList) table;
    Collision(crate::collision::Collision) table;
    RenderTarget(crate::render_target::RenderTarget) table;
    QuestText(crate::quest_text::QuestText) table;
    Model(crate::model::ModelFile) table;
    StageLayout(crate::stage_layout::StageLayout) table;
    Material(crate::material::Material) table;
    Scheduler(crate::scheduler::Scheduler) table;
    ObjCollision(crate::obj_collision::ObjCollision) table;
    EffectProvider(crate::effect_provider::EffectProvider) table;
    ModelMontage(crate::montage::ModelMontage) table;
    MotionList(crate::motion_list::MotionList) table;
    Zone(crate::zone::Zone) table;
    AiFsm(crate::xfs::AiFsm) table;
    BowActParamList(crate::xfs::BowActParamList) table;
    CameraParamList(crate::xfs::CameraParamList) table;
    CameraQuakeList(crate::xfs::CameraQuakeList) table;
    CnsIk(crate::xfs::CnsIk) table;
    FullbodyIkHuman2(crate::xfs::FullbodyIkHuman2) table;
    LoadingParam(crate::xfs::LoadingParam) table;
    OccluderEx(crate::xfs::OccluderEx) table;
    OmKey(crate::xfs::OmKey) table;
    OutlineParamList(crate::xfs::OutlineParamList) table;
    QuestList(crate::xfs::QuestList) table;
    Scenario(crate::xfs::Scenario) table;
    ShlParamList(crate::xfs::ShlParamList) table;
    SoundAttributeSe(crate::xfs::SoundAttributeSe) table;
    SoundMotionSe(crate::xfs::SoundMotionSe) table;
    SoundSequenceSe(crate::xfs::SoundSequenceSe) table;
    SoundSubMixerSet(crate::xfs::SoundSubMixerSet) table;
    StartPos(crate::xfs::StartPos) table;
    TblMenuComm(crate::xfs::TblMenuComm) table;
    TblMenuOption(crate::xfs::TblMenuOption) table;
    TexDetailEdit(crate::xfs::TexDetailEdit) table;
    Shader(crate::shader::Shader) table;
    ShaderPackage(crate::shader_package::ShaderPackage) table;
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
    let infos = ResourceId::ALL.iter().map(|id| id.info());
    let family = |family: Family| infos.clone().filter(move |info| info.family == family);
    let others = infos
        .clone()
        .filter(|info| !matches!(info.family, Family::Tbl2 | Family::Xfs));
    family(Family::Tbl2)
        .chain(family(Family::Xfs))
        .chain(others)
        .collect()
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
        let Kind::Resource(id) = self.kind;
        id.read(bytes, from)?.write(to)
    }

    /// The class's field table in `layout`: its records' fields in the order the file holds
    /// them (an XFS class's is the container's, since each file carries its own classes);
    /// `None` for a class that has none yet.
    pub fn field_table(&self, layout: Layout) -> Option<Vec<FieldRow>> {
        let Kind::Resource(id) = self.kind;
        id.field_table(layout)
    }
}
