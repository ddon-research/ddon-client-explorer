//! The GUI classes: their files are counted by version status, and two screens, the title and
//! the EXP gauge, export to JSON and YAML with their trees whole and import back byte for byte.

use crate::support::{FamilyInfo, format_of, walked};
use ddon_cli::document::TextForm;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::gui::Gui;

pub(crate) const FAMILY: FamilyInfo = FamilyInfo {
    versioned: &["rGUI"],
    ..FamilyInfo::NONE
};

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
    let Some((rom, _)) = walked() else {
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
