//! A screen (`rGUI`) as the draw list the game submits for one state: each drawn quad's
//! corners on the screen, its colours, its texture rectangle and its blend, and the stencil
//! masks around the nodes they clip, in the order `cGUIInstance::msgDraw` and
//! `cGUIObjRoot::msgDraw` draw them.
//!
//! - **Order:** each sibling list, instances and objects alike, sorted by `Priority` ascending
//!   and stable (`cGUIInstance::setPriority`, `cGUIObjRoot::msgPlay`'s bubble sort swaps only
//!   when the next is lower); walked depth first, a node before its children; later in front.
//! - **State:** a node's init parameters, then its sequence's, then each keyed parameter at the
//!   frame ([`state`]); an instance takes its init parameters.
//! - **Place:** [`place`]'s frames, the quad's corners from `Size` and `ControlPoint`.
//! - **Masks:** a polygon or texture whose `Mask` is 1, 2, 4 or 5 writes the stencil and is not
//!   drawn visibly; its children draw inside (1, 4) or outside (2, 5) it. At the top level 4
//!   is 1 and 5 is 2. Types 3 and 6 are alpha-map masks: the children's alpha is multiplied by
//!   the mask's (3), and 6 adds to the enclosing one (inferred: `applyAlphaMask`'s blend
//!   states are not read).
//! - **Texture sets:** `cGUIObjTextureSet`'s quads, the screen's vertices its extend data names
//!   (`cGUIObjTextureSet::setExtendData`, `draw`).
//! - **Text:** a `cGUIObjMessage`'s or `cGUIObjText`'s string, which code sets at run time, as
//!   the caller gives it, laid out in its font's glyphs (inferred, the rules on [`FontFace`]).
//! - **Blend:** [`blend`]'s states, by `BlendState`.
//!
//! What the draw list leaves out is in the [`Report`]: each node skipped with its reason, and
//! each feature not read (font filters, included screens, a blend drawn in another's place, the
//! inferred rules) with its count.

pub mod blend;
mod curve;
pub mod place;
pub mod state;
mod walk;

use crate::gui::Screen;
use crate::gui_font::Font;
use blend::{Blend, BlendStates};
use serde::Serialize;
use std::collections::BTreeMap;

/// The state a screen is drawn in.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    /// The sequence each animation plays, by name; an animation without it plays its first.
    pub sequence: String,
    /// The frame of the sequence.
    pub frame: f32,
    /// The target's width and height; `None` for the screen's `viewSize`.
    pub size: Option<[u32; 2]>,
    /// The instances set invisible at run time, by name, as the caller gives them.
    pub hidden: Vec<String>,
    /// The strings code sets on text objects, by the object's name or node path, as the caller
    /// gives them.
    pub texts: BTreeMap<String, String>,
}

/// A font a screen's `FONT` record names, with its pages' sizes in texels.
///
/// Text is laid out by these rules, each inferred from the font's records (the message draw is
/// not read): the glyphs scaled by `FontSize` over the font's `fontSize`; each line's glyphs
/// side by side, a glyph's `offset` in and its advance `w`, plus `LetterSpace`; lines
/// `maxAscent + maxDescent` apart plus `LineSpace`; a glyph's cell top at the line's ascent less
/// its height above its descent; and the block placed in the object's `Size` by its `Layout`,
/// `H | V << 4` (0 left or top, 1 centre, 2 right or bottom), each line placed on its own.
#[derive(Clone, Debug, PartialEq)]
pub struct FontFace {
    /// The font.
    pub font: Font,
    /// Each page's width and height, by its index.
    pub page_sizes: Vec<[u32; 2]>,
}

/// A screen's draw list in one state, and what it leaves out.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Scene {
    /// The target's width and height.
    pub size: [u32; 2],
    /// The steps, in submission order.
    pub steps: Vec<Step>,
    /// What was drawn, skipped and not read.
    pub report: Report,
}

/// One step of the draw list.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    /// A quad drawn.
    Draw(Quad),
    /// A stencil mask written by an invisible quad; the steps until its [`Step::EndMask`] draw
    /// inside or outside it.
    BeginMask {
        /// How the mask clips.
        kind: MaskKind,
        /// The mask's shape: the pixels where its alpha passes the test.
        quad: Quad,
    },
    /// The end of the innermost mask.
    EndMask,
}

/// `nGUI::MASK_TYPE`'s stencil masks, as they clip the nodes under them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MaskKind {
    /// `MASK_TYPE_ON` (1): inside the mask, within the enclosing one.
    On,
    /// `MASK_TYPE_REVERSE` (2): outside the mask, within the enclosing one.
    Reverse,
    /// `MASK_TYPE_ON_ADD` (4) under another mask: its shape added to the enclosing mask's, and
    /// inside the sum.
    OnAdd,
    /// `MASK_TYPE_REVERSE_ADD` (5) under another mask: its shape added to the enclosing mask's,
    /// and outside the sum.
    ReverseAdd,
    /// `MASK_TYPE_ALPHA` (3): the alpha of the nodes under it multiplied by the mask's alpha
    /// there, and by the enclosing alpha masks'.
    Alpha,
    /// `MASK_TYPE_ALPHA_ADD` (6) under another alpha mask: its alpha added to the enclosing
    /// mask's, clamped to 1 (inferred: the write's blend state is not read); at the top level
    /// it is `Alpha`.
    AlphaAdd,
}

/// A quad: four corners, each with its colour and texture coordinate.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Quad {
    /// The node, as the path of instance and object names to it.
    pub node: String,
    /// The corners on the screen, in pixels: left-top, right-top, left-bottom, right-bottom.
    pub corners: [[f32; 2]; 4],
    /// Each corner's colour, red, green, blue and alpha from 0 to 1.
    pub colors: [[f32; 4]; 4],
    /// The texture and each corner's coordinate in it; `None` for a polygon.
    pub texture: Option<TextureUv>,
    /// The blend.
    pub blend: Blend,
}

/// A quad's texture and each corner's coordinate in it from 0 to 1 (`mTextureRect` in the
/// texture's pixels times the record's `invSize`; a glyph's cell over its page's size).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TextureUv {
    /// The texture.
    pub source: TextureSource,
    /// Each corner's coordinate, in the corners' order.
    pub uv: [[f32; 2]; 4],
}

/// The image a quad samples.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TextureSource {
    /// The screen's `TEXTURE` record of this id.
    Screen {
        /// The record's id.
        id: u32,
    },
    /// A page of the font the screen's `FONT` record of this id names, its glyphs' coverage
    /// in its alpha over white.
    FontPage {
        /// The `FONT` record's id.
        font: u32,
        /// The page's index.
        page: u32,
    },
}

/// What a scene drew, skipped and did not read.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Report {
    /// The sequence and frame drawn.
    pub sequence: String,
    /// The frame.
    pub frame: f32,
    /// The instances the caller set invisible, as given.
    pub hidden: Vec<String>,
    /// The strings drawn on text objects, by node, as the caller gave them.
    pub texts: BTreeMap<String, String>,
    /// Each node drawn or masking, in submission order.
    pub drawn: Vec<Drawn>,
    /// Each node not drawn, with its reason.
    pub skipped: Vec<Skipped>,
    /// Each feature met and not read, with its count.
    pub unread: BTreeMap<String, usize>,
}

/// A node drawn.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Drawn {
    /// The node's path.
    pub node: String,
    /// `polygon`, `texture`, `texture set`, `text`, or `mask` for an invisible mask quad.
    pub kind: String,
    /// The blend state drawn with.
    pub state: String,
    /// The quad's bounds on the screen: left, top, right, bottom.
    pub bounds: [f32; 4],
}

/// A node not drawn.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Skipped {
    /// The node's path.
    pub node: String,
    /// Why.
    pub why: String,
}

impl Report {
    /// Counts one more of `feature`.
    pub fn unread(&mut self, feature: impl Into<String>) {
        *self.unread.entry(feature.into()).or_default() += 1;
    }
}

/// `screen`'s draw list in the state `request` names, blended by `blends`, its text in `fonts`
/// by `FONT` record id.
pub fn scene(
    screen: &Screen,
    request: &Request,
    blends: &BlendStates,
    fonts: &BTreeMap<u32, FontFace>,
) -> Scene {
    walk::Walk::run(screen, request, blends, fonts)
}
