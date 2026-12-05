//! What the gui family adds to the whole folder's checks; its rows read the
//! client's files through the command line.

use crate::support::FamilyInfo;
use ddon_schema::browser_font::BrowserFont;
use ddon_schema::core::Resource;
use ddon_schema::gui::Gui;
use ddon_schema::gui_font::GuiFont;
use ddon_schema::gui_icon_info::GuiIconInfo;

pub(crate) const FAMILY: FamilyInfo = FamilyInfo {
    versioned: &[
        GuiFont::CLASS,
        BrowserFont::CLASS,
        Gui::CLASS,
        GuiIconInfo::CLASS,
    ],
    same_crossed: &[GuiFont::CLASS, BrowserFont::CLASS, GuiIconInfo::CLASS],
    ..FamilyInfo::NONE
};
