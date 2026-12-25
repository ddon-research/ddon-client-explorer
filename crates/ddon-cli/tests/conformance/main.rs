//! Conformance of the command line on the real client folder `DDON_CLIENT_DIR` names (its
//! `nativePC/rom`): each family's rows run a command over named files. The resource classes,
//! the exports, the archives' entries and the folder's unread classes are their own crates'
//! suites. Each family's own checks are in its module. Without the folder each test reports `unavailable`
//! and checks nothing.
//!
//! A test that walks the folder's files is a milestone row, `#[ignore = "milestone: …"]` with
//! what it walks: it runs only when the whole suite does. The other rows read named files.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod archive;
mod modding;
mod support;

/// The families, each a module of its own.
macro_rules! families {
    ($($family:ident),* $(,)?) => {
        $(mod $family;)*
    };
}

families!(
    client_01010004,
    client_02030010,
    index,
    enrich,
    event,
    event_export,
    material,
    mod_check,
    pose,
    shader,
    shader_pick,
    sound,
    sound_import,
    texture,
    dependencies,
    stage_deps,
    stage_events,
    gui_deps,
    gui_export,
    gui_render,
    xfs,
    xfs_readability,
    start_pos,
    map,
    linkage_enemy,
);
