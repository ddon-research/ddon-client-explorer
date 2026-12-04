//! The GUI classes: their files are counted by version status, the fonts (whose PS4 layout is
//! the PC's) cross to the PS4 and back, the browser font's texture has a glyph in the cell of
//! each slot and nothing in the others, and two screens, the title and the EXP gauge, export to
//! JSON and YAML with their trees whole and import back byte for byte. The button font's icons
//! are read from their named file and written back.

use crate::support::{FamilyInfo, format_of, rom, walked};
use ddon_cli::document::TextForm;
use ddon_client::Layout;
use ddon_client::browser_font::{
    BrowserFont, GLYPH, PAGES, SIDE, SLOTS_PER_FILE, cell_of, slot_codes,
};
use ddon_client::core::Resource;
use ddon_client::gui::Gui;
use ddon_client::gui_font::GuiFont;
use ddon_client::gui_icon_info::{GuiIconInfo, IconInfo};
use std::path::PathBuf;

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

#[test]
fn the_button_fonts_icons_give_their_names_and_codes_and_write_back() {
    let Some(rom) = rom() else {
        return;
    };
    let file = "ui/gui_cmn/ui/00_font/ddobtn.gii";
    let bytes = std::fs::read(rom.join(file)).expect("reads");
    let model = GuiIconInfo::read(&bytes, Layout::Pc).expect("reads");
    let icons = match &model {
        GuiIconInfo::V10000(infos) => Some(&infos.icons),
        GuiIconInfo::Unknown { .. } => None,
    };
    let named = |icon: &IconInfo| {
        (icon.icon_name.as_bytes().to_vec(), icon.code)
    };
    // 126 icons, from `KB_1` at the code 0x31 to `KB_Num9`.
    assert_eq!(icons.map(Vec::len), Some(126));
    let first = icons.and_then(|icons| icons.first()).map(named);
    assert_eq!(first, Some((b"KB_1".to_vec(), 0x31)));
    let last = icons.and_then(|icons| icons.last()).map(named);
    assert_eq!(last.map(|(name, _)| name), Some(b"KB_Num9".to_vec()));
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

/// The browser font's files, `fontjpn00` holding the first [`SLOTS_PER_FILE`] slots and
/// `fontjpn01` the rest: each slot's glyph cell has coverage on its page, and every other cell
/// of every page is empty.
#[test]
#[ignore = "milestone: every page of the browser font"]
fn every_browser_font_slot_has_its_glyph() {
    let Some((_, paths)) = walked() else {
        return;
    };
    let mut fonts: Vec<&PathBuf> = paths
        .iter()
        .filter(|path| format_of(path).is_some_and(|format| format.class == BrowserFont::CLASS))
        .collect();
    fonts.sort();
    let slots = u32::try_from(slot_codes().len()).expect("fits");
    let mut glyphs = 0;
    for (file, path) in (0u32..).zip(&fonts) {
        let bytes = std::fs::read(path).expect("the file reads");
        let data = match BrowserFont::read(&bytes, Layout::Pc).expect("the font reads") {
            BrowserFont::V20140000(data) => Some(data),
            BrowserFont::Unknown { .. } => None,
        }
        .expect("the season 2 version");
        let pages: Vec<Vec<u8>> = (0..PAGES)
            .map(|page| data.coverage_page(page).expect("the texture's size"))
            .collect();
        for in_file in 0..SLOTS_PER_FILE {
            let slot = file * SLOTS_PER_FILE + in_file;
            let cell = cell_of(slot % SLOTS_PER_FILE).expect("a cell of the first file");
            let page = &pages[usize::from(cell.page)];
            let covered = (cell.y..cell.y + GLYPH).any(|y| {
                (cell.x..cell.x + GLYPH).any(|x| {
                    let at = usize::try_from(y).expect("fits") * SIDE
                        + usize::try_from(x).expect("fits");
                    page[at] != 0
                })
            });
            assert_eq!(covered, slot < slots, "{} slot {slot}", path.display());
            glyphs += usize::from(covered);
        }
    }
    eprintln!(
        "conformance: rBrowserFont: {} files, {glyphs} glyphs, one per slot",
        fonts.len()
    );
}

/// Each screen: its path under `rom`, and its animations, objects, instances, textures and
/// fonts.
const SCREENS: [(&str, [usize; 5]); 2] = [
    (
        "launcher/ui/l_uGUITitle/ui/05_title/title_00.gui",
        [9, 72, 14, 8, 2],
    ),
    ("ui/uGUIGaugeExp/ui/01_hud/gauge_exp.gui", [2, 24, 3, 2, 4]),
];

#[test]
fn the_title_and_the_exp_gauge_export_whole_and_import_back() {
    let Some(rom) = rom() else {
        return;
    };
    for (relative, counts) in SCREENS {
        let path = rom.join(relative);
        let bytes = std::fs::read(&path).expect("the screen reads");
        let screen = match Gui::read(&bytes, Layout::Pc).expect("it reads") {
            Gui::V21f13(screen) => Some(screen),
            Gui::Unknown { .. } => None,
        }
        .expect("a screen of version 0x21f13");
        let sections = &screen.sections;
        let found = [
            sections.animations.len(),
            sections.objects.len(),
            sections.instances.len(),
            sections.textures.len(),
            sections.fonts.len(),
        ];
        assert_eq!(found, counts, "{relative}");
        let format = format_of(&path).expect("rGUI reads it");
        for form in [TextForm::Json, TextForm::Yaml] {
            assert_eq!(
                crate::through(format, &bytes, form).as_ref(),
                Ok(&bytes),
                "{relative} {form:?}"
            );
        }
        eprintln!(
            "conformance: {relative}: {} animations, {} objects, {} instances, {} textures, {} \
             fonts, through JSON and YAML",
            found[0], found[1], found[2], found[3], found[4]
        );
    }
}
