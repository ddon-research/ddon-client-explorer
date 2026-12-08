//! Screens (rGUI) naming resources, and fonts (rGUIFont) with texture pages, written with the
//! schema.

use ddon_client::core::Resource;
use ddon_client::gui::resources::{GeneralResource, Linked, Texture};
use ddon_client::gui::sections::Sections;
use ddon_client::gui::{Gui, Screen};
use ddon_client::gui_font::{Font, GuiFont};
use ddon_client::{Layout, Text};

/// A resource a screen names: its record's section and its path, `None` for a record whose
/// `pathOffset` is 0xffffffff.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Named<'a> {
    /// A `TEXTURE` record of `rtype` 0 (rTexture) or 1 (rRenderTargetTexture).
    Texture {
        /// The record's `rtype`.
        rtype: u8,
        /// The path.
        path: Option<&'a str>,
    },
    /// A `FONT` record.
    Font(Option<&'a str>),
    /// A `MESSAGE` record.
    Message(Option<&'a str>),
    /// A `GUIRESOURCE` record.
    Screen(Option<&'a str>),
    /// A `GENERALRESOURCE` record of the class `dti`.
    General {
        /// The record's `dtiId`.
        dti: u32,
        /// The path.
        path: Option<&'a str>,
    },
}

/// A PC screen naming `named`, each record's id its place in its section.
pub fn screen(named: &[Named<'_>]) -> Vec<u8> {
    let mut sections = Sections::default();
    let offset = |path: Option<&str>, strings: &mut Vec<Text>| {
        path.map_or(u32::MAX, |path| {
            let at: usize = strings.iter().map(|text| text.as_bytes().len() + 1).sum();
            strings.push(Text::from(path));
            u32::try_from(at).expect("the pool is small")
        })
    };
    let mut strings = Vec::new();
    for name in named {
        match *name {
            Named::Texture { rtype, path } => {
                let path_offset = offset(path, &mut strings);
                sections.textures.push(Texture {
                    id: u32::try_from(sections.textures.len()).expect("few records"),
                    rtype,
                    resize: false,
                    l: 0,
                    t: 0,
                    r: 0,
                    b: 0,
                    clamp: [0.0; 4],
                    inv_size: [0.0; 2],
                    path_offset,
                    name_offset: u32::MAX,
                });
            }
            Named::Font(path) | Named::Message(path) | Named::Screen(path) => {
                let path_offset = offset(path, &mut strings);
                let records = match name {
                    Named::Font(_) => &mut sections.fonts,
                    Named::Message(_) => &mut sections.messages,
                    _ => &mut sections.gui_resources,
                };
                records.push(Linked {
                    id: u32::try_from(records.len()).expect("few records"),
                    path_offset,
                });
            }
            Named::General { dti, path } => {
                let path_offset = offset(path, &mut strings);
                sections.general_resources.push(GeneralResource {
                    id: u32::try_from(sections.general_resources.len()).expect("few records"),
                    dti_id: dti,
                    path_offset,
                });
            }
        }
    }
    sections.strings = strings;
    Gui::V21f13(Box::new(Screen {
        attr: 0,
        update_time: 0,
        instance_id: 0,
        flow_id: 0,
        variable_id: 0,
        start_instance_index: 0,
        font_filter_num: 0,
        inst_exe_param_num: 0,
        vertex_buffer_size: 0,
        base_z: 0,
        framerate_mode: 0,
        language_setting_no: 0,
        view_size: [1280, 720],
        start_flow_index: 0,
        inst_exe_param_offset: 0,
        sections,
    }))
    .write(Layout::Pc)
    .expect("the screen writes")
}

/// A PC font of `pages` texture pages at `path`, their suffix `_ID_HQ`.
pub fn font(path: &str, pages: u32) -> Vec<u8> {
    GuiFont::V10C06(Font {
        attr: 0,
        suffix: 3,
        font_type: 1,
        font_size: 24,
        texture_num: pages,
        max_ascent: 0.0,
        max_descent: 0.0,
        descents: Vec::new(),
        texture_path: Text::from(path),
        chars: Vec::new(),
        dynamic: None,
    })
    .write(Layout::Pc)
    .expect("the font writes")
}
