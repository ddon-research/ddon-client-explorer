//! The window over a synthetic client: opening it from the cache or the source, the tree's
//! filters, the reads a selection makes, the tabs' views and player, and the window driven by
//! its accessible labels.

#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod common;
mod doc_shots;
mod drawn;
mod driven;
mod edit;
mod edit_fixes;
mod effects_events_3d;
mod effects_perf;
mod event_convo_ui;
mod export_io;
mod filters;
mod gui_parity_io;
mod gui_parity_io_2;
mod gui_parity_ui;
mod handlers;
mod item_npc_3d;
mod map_markers;
mod maps;
mod modder_ux;
mod modder_ux_ui;
mod model3d;
mod model3d_camera;
mod model3d_variants;
mod nav_state;
mod navmesh_effects_ui;
mod objects;
mod objects_domains;
mod objects_domains_files;
mod objects_domains_fixture;
mod objects_rich_panels;
mod objects_rich_panels_extra;
mod opening;
mod palette;
mod pick;
mod picture;
mod reads;
mod shader_attach_diag;
mod shader_replace;
mod shader_tiers;
mod shader_wiring;
mod sound;
mod sound_multichannel;
mod stage_drawn;
mod stage_instanced;
mod steer;
mod table_inline;
mod tabs;
mod translation;
mod ux;
mod ux_cleanup;
mod visual_editors;
