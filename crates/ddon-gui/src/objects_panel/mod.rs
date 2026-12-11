//! Dedicated right-hand `Details` pane (`Pane::ObjectDetails`) for rich domain panels:
//! Items, Equipment, Dialogs, Jobs & Skills, Areas & Warps, Shops & Crafting, Awards & Guides,
//! and Quests.

pub mod areas;
pub mod awards;
pub mod data;
pub mod data_areas;
pub mod data_more;
pub mod data_quest;
pub mod dialog;
pub mod item;
pub mod jobs;
pub mod quest;
pub mod shop_craft;

use crate::objects::{Kind, Object};
use crate::objects_view::IconCache;
use crate::picture::Rgba;
use crate::state::{Opening, State};
use data::{DialogDetail, JobSkillDetail, load_dialog, load_job_skill};
use data_areas::{AreaWarpDetail, load_area_warp};
use data_more::{AwardDetail, ShopCraftDetail, load_award, load_shop_craft};
use data_quest::{QuestDetail, load_quest};
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions, Ui};
use item::{ItemDetail, load_item_detail};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Whether `kind` has a rich right-hand panel in [`crate::ui::Pane::ObjectDetails`].
#[must_use]
pub const fn supports_rich_panel(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Item
            | Kind::Equipment
            | Kind::Dialog
            | Kind::JobSkill
            | Kind::Area
            | Kind::ShopCraft
            | Kind::Achievement
            | Kind::Quest
    )
}

/// Loaded rich payload for the currently chosen object.
#[derive(Debug, Clone)]
pub enum RichPayload {
    /// Item or equipment payload.
    Item(Result<ItemDetail, String>),
    /// Dialog reader payload.
    Dialog(DialogDetail),
    /// Job, skill, or ability payload.
    JobSkill(Result<JobSkillDetail, String>),
    /// Area, land, spot, or warp payload.
    Area(Result<AreaWarpDetail, String>),
    /// Shop goods or craft table payload.
    ShopCraft(Result<ShopCraftDetail, String>),
    /// Achievement, emote, or tutorial payload.
    Award(Result<AwardDetail, String>),
    /// Quest summary and objectives payload.
    Quest(QuestDetail),
}

/// GPU texture handle cache for skill icons and tutorial illustrations.
#[derive(Default)]
pub struct RgbaTextureCache {
    handles: BTreeMap<(String, usize), TextureHandle>,
}

impl RgbaTextureCache {
    /// Uploads `rgba` once per `(key, ptr)` pair and returns its `TextureHandle`.
    pub fn texture(&mut self, ui: &Ui, key: &str, rgba: &Arc<Rgba>) -> TextureHandle {
        let addr = Arc::as_ptr(rgba).addr();
        let cache_key = (key.to_owned(), addr);
        if let Some(handle) = self.handles.get(&cache_key) {
            return handle.clone();
        }
        let size = [
            usize::try_from(rgba.width).unwrap_or(0),
            usize::try_from(rgba.height).unwrap_or(0),
        ];
        let image = ColorImage::from_rgba_unmultiplied(size, &rgba.pixels);
        let handle =
            ui.ctx()
                .load_texture(format!("rich_{key}_{addr}"), image, TextureOptions::LINEAR);
        self.handles.insert(cache_key, handle.clone());
        handle
    }
}

/// Interactive per-panel state held across frames for [`crate::ui::Pane::ObjectDetails`].
#[derive(Default)]
pub struct RichPanelState {
    loaded_choice: Option<u64>,
    loaded_key: Option<(Kind, String)>,
    /// Loaded structured payload for the active object.
    pub payload: Option<RichPayload>,
    /// Search filter inside Dialog reader.
    pub dialog_query: String,
    /// Selected level index (0-based) inside Custom Skill level browser.
    pub skill_level: usize,
    /// Search filter inside Job/Skill/Ability browser.
    pub job_query: String,
    /// Search filter inside Shop & Craft tables.
    pub shop_query: String,
    /// Active ShopGoods category filter (`None` = All).
    pub shop_category: Option<u8>,
    /// Current 0-based page index inside Tutorial Guide viewer.
    pub tutorial_page: usize,
    /// Cached GPU textures for icons and tutorial illustrations.
    pub textures: RgbaTextureCache,
}

impl RichPanelState {
    /// Ensures [`Self::payload`] reflects the object currently chosen in `state`.
    pub fn ensure(&mut self, state: &State) {
        let Some((at, object)) = chosen_object(state) else {
            self.loaded_choice = None;
            self.loaded_key = None;
            self.payload = None;
            return;
        };
        if !supports_rich_panel(object.kind) {
            self.loaded_choice = None;
            self.loaded_key = None;
            self.payload = None;
            return;
        }
        let key = (object.kind, object.id.clone());
        let choice_stamp = state.game.choice.max(u64::try_from(at).unwrap_or(0) + 1);
        if self.loaded_key.as_ref() == Some(&key)
            && self.loaded_choice == Some(choice_stamp)
            && self.payload.is_some()
        {
            return;
        }
        let Some(records) = &state.records else {
            return;
        };
        self.loaded_choice = Some(choice_stamp);
        self.loaded_key = Some(key);
        self.dialog_query.clear();
        self.skill_level = 0;
        self.job_query.clear();
        self.shop_query.clear();
        self.shop_category = None;
        self.tutorial_page = 0;
        let catalogue = state.game.catalogue.as_deref();
        self.payload = Some(match object.kind {
            Kind::Item | Kind::Equipment => {
                RichPayload::Item(load_item_detail(records, &state.tree, &object))
            }
            Kind::Dialog => RichPayload::Dialog(load_dialog(records, &state.tree, &object)),
            Kind::JobSkill => RichPayload::JobSkill(load_job_skill(records, &state.tree, &object)),
            Kind::Area => {
                RichPayload::Area(load_area_warp(records, &state.tree, catalogue, &object))
            }
            Kind::ShopCraft => {
                RichPayload::ShopCraft(load_shop_craft(records, &state.tree, catalogue, &object))
            }
            Kind::Achievement => RichPayload::Award(load_award(records, &state.tree, &object)),
            Kind::Quest => RichPayload::Quest(load_quest(records, &state.tree, &object)),
            _ => return,
        });
    }
}

fn chosen_object(state: &State) -> Option<(usize, Object)> {
    let at = state.game.chosen?;
    let obj = state.game.catalogue.as_ref()?.objects.get(at)?.clone();
    Some((at, obj))
}

/// Draws the [`crate::ui::Pane::ObjectDetails`] tab.
pub(crate) fn tab(
    state: &mut State,
    panel: &mut RichPanelState,
    icon_cache: &mut IconCache,
    ui: &mut Ui,
) {
    if !matches!(state.opening, Opening::Open(_)) {
        ui.label("No client open");
        return;
    }
    panel.ensure(state);
    let Some(payload) = panel.payload.clone() else {
        ui.label("Choose an Item, Equipment, Dialog, Job & Skill, Area/Warp, Shop/Craft, Award/Guide, or Quest in Objects to view its details.");
        return;
    };
    match payload {
        RichPayload::Item(res) => match res {
            Ok(detail) => item::show(state, &detail, icon_cache, ui),
            Err(why) => drop(ui.label(format!("Not read: {why}"))),
        },
        RichPayload::Dialog(detail) => dialog::show(state, &detail, &mut panel.dialog_query, ui),
        RichPayload::JobSkill(res) => match res {
            Ok(detail) => jobs::show(state, &detail, panel, ui),
            Err(why) => drop(ui.label(format!("Not read: {why}"))),
        },
        RichPayload::Area(res) => match res {
            Ok(detail) => areas::show(state, &detail, ui),
            Err(why) => drop(ui.label(format!("Not read: {why}"))),
        },
        RichPayload::ShopCraft(res) => match res {
            Ok(detail) => shop_craft::show(state, &detail, panel, icon_cache, ui),
            Err(why) => drop(ui.label(format!("Not read: {why}"))),
        },
        RichPayload::Award(res) => match res {
            Ok(detail) => awards::show(&detail, panel, ui),
            Err(why) => drop(ui.label(format!("Not read: {why}"))),
        },
        RichPayload::Quest(detail) => quest::show(state, &detail, ui),
    }
}

/// Draws an optional `Rgba` thumbnail at `size` logical pixels.
pub(crate) fn draw_rgba(
    ui: &mut Ui,
    cache: &mut RgbaTextureCache,
    key: &str,
    rgba: &Arc<Rgba>,
    size: egui::Vec2,
) {
    let handle = cache.texture(ui, key, rgba);
    ui.image((handle.id(), size));
}
