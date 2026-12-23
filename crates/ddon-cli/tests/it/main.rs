//! ddon-cli's integration tests in one binary: a module per family of tests, and the
//! helpers they share.

#[path = "../../../ddon-client/tests/it/montage_builder.rs"]
mod montage_builder;
#[expect(
    clippy::expect_used,
    reason = "the helpers fail the test through expect"
)]
mod npc_client;
#[expect(
    clippy::expect_used,
    reason = "the helpers fail the test through expect"
)]
mod stage_client;

mod archives;
mod binary;
mod browser_fonts;
mod camera;
mod catalog;
mod check;
mod client_build;
mod collision;
mod documents;
mod enemy;
mod enrich_files;
mod enrich_resources;
mod event_export;
mod event_resolve;
mod events;
mod export_extensions;
mod fonts;
mod gui_deps;
mod gui_export;
mod gui_render;
mod in_place_find;
mod map;
mod mod_check;
mod mod_check_refs;
mod mod_extended;
mod mod_extended_checks;
mod mod_init_add;
mod modding;
mod model_materials;
mod motion;
mod names;
mod navmesh;
mod npc;
mod packing;
mod render;
mod resolve;
mod run;
mod savedata;
mod shader_author;
mod shader_fork;
mod shader_hlsl_effect;
mod shader_mfx;
mod shader_programs;
mod shader_proven;
mod shader_proven_fxc;
mod shader_reach;
mod shader_replace;
mod shader_reverse;
mod shader_solve;
mod shader_source;
mod shader_specialize;
mod sounds;
mod stage_deps;
mod stage_events;
mod stage_export;
mod stage_import;
mod stage_scene_meshes;
mod textures;
mod verify_client;
mod xfs_document;
mod zone_document;
