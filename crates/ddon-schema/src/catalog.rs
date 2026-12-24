//! Which class reads which file: every class this crate reads, as a [`ClassInfo`] (its name,
//! extension, family, PS4 route and season 2 version), found by extension or by name. The
//! classes with a module of their own are listed once, in `resources!`'s table, which gives
//! their [`AnyResource`] and the dispatch to each class's [`Resource`] read and write.

use crate::core::model;
use crate::core::{Family, FieldTable, Ps4Route, ReadContext, Resource, VersionStatus};
use crate::dti;
use crate::{Error, FieldRow, Layout, VersionInfo};
use schemars::{Schema, SchemaGenerator};
use serde::Serialize;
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
    /// Each version with a cited layout, the builds it is cited for and where; empty for a
    /// format without a version.
    pub versions: &'static [VersionInfo],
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
        #[model]
        #[derive(Debug, Clone, PartialEq)]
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

            /// Reads `bytes`, a file of this class, in `ctx`, a [`ReadContext`] or a [`Layout`].
            pub fn read(
                self,
                bytes: &[u8],
                ctx: impl Into<ReadContext>,
            ) -> Result<AnyResource, Error> {
                let ctx = ctx.into();
                match self {
                    $(Self::$variant => {
                        <$ty as Resource>::read(bytes, &ctx).map(AnyResource::$variant)
                    })*
                }
            }

            /// Its field table in `layout`.
            pub fn field_table(self, layout: Layout) -> Vec<FieldRow> {
                match self {
                    $(Self::$variant => <$ty as FieldTable>::field_table(layout),)*
                }
            }

            /// Its model's JSON Schema, the definitions it names added to `generator`'s.
            pub fn schema(self, generator: &mut SchemaGenerator) -> Schema {
                match self {
                    $(Self::$variant => generator.subschema_for::<$ty>(),)*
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

            /// Writes the file in `ctx`, a [`ReadContext`] or a [`Layout`].
            pub fn write(&self, ctx: impl Into<ReadContext>) -> Result<Vec<u8>, Error> {
                let ctx = ctx.into();
                match self {
                    $(Self::$variant(model) => model.write(&ctx),)*
                }
            }

            /// The file's version against the build `ctx` names.
            pub fn version_status(&self, ctx: &ReadContext) -> VersionStatus {
                match self {
                    $(Self::$variant(model) => model.version_status(ctx),)*
                }
            }
        }
    };
}

crate::tbl2::with_tables! {
    Texture(crate::texture::Texture);
    Wave(crate::wave::Wave);
    OggVorbis(crate::sound_source_ogg::OggVorbis);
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
    ModelMontageEm(crate::montage_em::ModelMontageEm);
    PlPartsInfo(crate::parts_info::PlPartsInfo);
    EquipPartsInfo(crate::parts_info::EquipPartsInfo);
    ArchiveListArray(crate::archive_list::ArchiveListArray);
    RigidBody(crate::rigid_body::RigidBody);
    SoundDirectionalSet(crate::sound_set::SoundDirectionalSet);
    SoundCurveSet(crate::sound_set::SoundCurveSet);
    NpcEditData(crate::npc_edit::NpcEditData);
    CharacterEdit(crate::character_edit::CharacterEdit);
    ItemList(crate::item_list::ItemList);
    MotionList(crate::motion_list::MotionList);
    StageAdjoinList(crate::stage_adjoin::StageAdjoinList);
    StageInfo(crate::stage_info::StageInfo);
    StageList(crate::stage_list::StageList);
    OmParamTable(crate::om_param::OmParamTable);
    Zone(crate::zone::Zone);
    NavigationMesh(crate::navigation::NavigationMesh);
    LayoutGroupParamList(crate::layout_group::LayoutGroupParamList);
    AiFsm(crate::xfs::AiFsm);
    BowActParamList(crate::xfs::BowActParamList);
    CameraParamList(crate::xfs::CameraParamList);
    CameraQuakeList(crate::xfs::CameraQuakeList);
    CnsIk(crate::xfs::CnsIk);
    FullbodyIkHuman2(crate::xfs::FullbodyIkHuman2);
    LoadingParam(crate::xfs::LoadingParam);
    OccluderEx(crate::xfs::OccluderEx);
    OmKey(crate::xfs::OmKey);
    OutlineParamList(crate::xfs::OutlineParamList);
    QuestList(crate::xfs::QuestList);
    Scenario(crate::xfs::Scenario);
    ShlParamList(crate::xfs::ShlParamList);
    SoundAttributeSe(crate::xfs::SoundAttributeSe);
    SoundMotionSe(crate::xfs::SoundMotionSe);
    SoundSequenceSe(crate::xfs::SoundSequenceSe);
    SoundSubMixerSet(crate::xfs::SoundSubMixerSet);
    StartPos(crate::xfs::StartPos);
    TblMenuComm(crate::xfs::TblMenuComm);
    TblMenuOption(crate::xfs::TblMenuOption);
    TexDetailEdit(crate::xfs::TexDetailEdit);
    Shader(crate::shader::Shader);
    ShaderPackage(crate::shader_package::ShaderPackage);
    GuiFont(crate::gui_font::GuiFont);
    BrowserFont(crate::browser_font::BrowserFont);
    Gui(crate::gui::Gui);
    CameraList(crate::camera_list::CameraList);
    LocationData(crate::location::LocationData);
    StageCustom(crate::stage_custom::StageCustom);
    StageCustomParts(crate::stage_custom::StageCustomParts);
    StageCustomPartsEx(crate::stage_custom::StageCustomPartsEx);
    EditStageParam(crate::edit_stage::EditStageParam);
    GuiMapSetting(crate::map::GuiMapSetting);
    FieldMapData(crate::map::FieldMapData);
    MapSpotData(crate::map::spot::MapSpotData);
    MapSpotStageList(crate::map::spot::MapSpotStageList);
    StageConnect(crate::stage_connect::StageConnect);
    StageJoint(crate::stage_connect::StageJoint);
    FieldAreaAdjoinList(crate::field_area::FieldAreaAdjoinList);
    FieldAreaList(crate::field_area::FieldAreaList);
    Sky(crate::sky::Sky);
    StarCatalog(crate::sky::StarCatalog);
    TinyChain(crate::tiny_chain::TinyChain);
    GrassWind(crate::grass_wind::GrassWind);
    Grass(crate::grass::Grass);
    SwingModel(crate::swing_model::SwingModel);
    DeformWeightMap(crate::deform_weight_map::DeformWeightMap);
    SoundSubMixer(crate::sound_sub_mixer::SoundSubMixer);
    Occluder(crate::occluder::Occluder);
    SoundReverb(crate::sound_reverb::SoundReverb);
    Vibration(crate::vibration::Vibration);
    Effect2D(crate::effect_2d::Effect2D);
    EffectStrip(crate::effect_strip::EffectStrip);
    FreeF32Tbl(crate::free_f32_tbl::FreeF32Tbl);
    SoundEq(crate::sound_eq::SoundEq);
    LanguageResIdConverter(crate::language_res_id::LanguageResIdConverter);
    PlantTree(crate::plant_tree::PlantTree);
    EmoteGroup(crate::emote_group::EmoteGroup);
    NpcEmoMyRoom(crate::npc_emo_my_room::NpcEmoMyRoom);
    NpcMotMyRoom(crate::npc_mot_my_room::NpcMotMyRoom);
    NpcMotionSet(crate::npc_motion_set::NpcMotionSet);
    PartnerPawnTalk(crate::partner_pawn_talk::PartnerPawnTalk);
    SoundBossBgm(crate::sound_boss_bgm::SoundBossBgm);
    AbilityList(crate::ability_list::AbilityList);
    MagicCommandList(crate::magic_command::MagicCommandList);
    ThinkData(crate::think_data::ThinkData);
    CharParamEnemy(crate::char_param_enemy::CharParamEnemy);
    SoundHitInfo(crate::sound_hit_info::SoundHitInfo);
    StaminaDecTbl(crate::stamina_dec_tbl::StaminaDecTbl);
    GuiIconInfo(crate::gui_icon_info::GuiIconInfo);
    NpcLedgerList(crate::npc_ledger_list::NpcLedgerList);
    LinkageEnemy(crate::linkage_enemy::LinkageEnemy);
    AreaInfo(crate::framed::AreaInfo);
    CraftArmQualityParam(crate::craft_s1::CraftArmQualityParam);
    CraftSkillBurst(crate::craft_s1::CraftSkillBurst);
    CraftSkillGain(crate::craft_s1::CraftSkillGain);
    CraftSkillStr(crate::craft_s1::CraftSkillStr);
    CraftWepQualityParam(crate::craft_s1::CraftWepQualityParam);
    CraftRecipe(crate::craft_s1::CraftRecipe);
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

/// A class name no class this crate reads has.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("no class `{0}` is one the schema reads")]
pub struct UnknownClass(pub String);

/// The classes `names` names, in their order, or every class this crate reads when `names` is
/// empty; a name no class has is refused.
pub fn select(names: &[String]) -> Result<Vec<&'static ClassInfo>, UnknownClass> {
    if names.is_empty() {
        return Ok(all().iter().collect());
    }
    names
        .iter()
        .map(|name| by_class(name).ok_or_else(|| UnknownClass(name.clone())))
        .collect()
}

/// The class whose files have `extension` (without the dot), if this crate reads it.
pub fn by_extension(extension: &str) -> Option<&'static ClassInfo> {
    all().iter().find(|info| info.extension == extension)
}

/// The class named `class`, if this crate reads it.
pub fn by_class(class: &str) -> Option<&'static ClassInfo> {
    all().iter().find(|info| info.class == class)
}

/// The class a file's `extension` (without the dot) names, if this crate reads it: the class
/// whose extension it is, else the class whose DTI id it spells in eight hex digits, in either
/// case.
pub fn by_file_extension(extension: &str) -> Option<&'static ClassInfo> {
    by_extension(extension).or_else(|| {
        dti::type_id_of(extension)
            .and_then(dti::class_of)
            .and_then(|class| by_class(class.name))
    })
}

impl ClassInfo {
    /// The class of `R`, read by its own [`Resource`] as `id`.
    const fn of<R: Resource>(id: ResourceId) -> Self {
        Self {
            class: R::CLASS,
            extension: R::EXTENSION,
            family: R::FAMILY,
            ps4: R::PS4,
            versions: R::VERSIONS,
            kind: Kind::Resource(id),
        }
    }

    /// Reads `bytes` in `layout` and writes the model back in the same layout: the bytes a
    /// round trip gives, for the caller to compare.
    pub fn round_trip(&self, bytes: &[u8], layout: Layout) -> Result<Vec<u8>, Error> {
        self.convert(bytes, layout, layout)
    }

    /// What a file of the class holds that its load would not take as written, each a place
    /// in the file and what to do: a layout's records past their reservation. None for a class
    /// with no such rule.
    pub fn findings(&self, bytes: &[u8], layout: Layout) -> Result<Vec<String>, Error> {
        match self.class {
            crate::stage_layout::StageLayout::CLASS => crate::stage_layout::findings(bytes, layout),
            _ => Ok(Vec::new()),
        }
    }

    /// Reads `bytes` in `ctx` and writes the model back in the same build context: the bytes a
    /// round trip gives, for the caller to compare.
    pub fn round_trip_in(
        &self,
        bytes: &[u8],
        ctx: impl Into<ReadContext>,
    ) -> Result<Vec<u8>, Error> {
        let ctx = ctx.into();
        self.convert_in(bytes, ctx, ctx)
    }

    /// Reads `bytes` in `from` and writes the model in `to`.
    pub fn convert(&self, bytes: &[u8], from: Layout, to: Layout) -> Result<Vec<u8>, Error> {
        self.convert_in(bytes, from, to)
    }

    /// Reads `bytes` in `from` and writes the model in `to`, each a [`ReadContext`] or a
    /// [`Layout`].
    pub fn convert_in(
        &self,
        bytes: &[u8],
        from: impl Into<ReadContext>,
        to: impl Into<ReadContext>,
    ) -> Result<Vec<u8>, Error> {
        let Kind::Resource(id) = self.kind;
        id.read(bytes, from)?.write(to)
    }

    /// The class's field table in `layout`: its records' fields in the order the file holds
    /// them (an XFS class's is the container's, since each file carries its own classes).
    pub fn field_table(&self, layout: Layout) -> Vec<FieldRow> {
        let Kind::Resource(id) = self.kind;
        id.field_table(layout)
    }
}
