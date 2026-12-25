//! ddon-export's integration tests in one binary: a module per family of tests, and the
//! helpers they share.

#[cfg(feature = "model")]
mod model_two_primitives;

#[cfg(feature = "model")]
mod camera;
#[cfg(feature = "model")]
mod collision_import;
#[cfg(feature = "document")]
mod convo_graph;
#[cfg(feature = "document")]
mod document;
#[cfg(feature = "document")]
mod edit_ledger;
#[cfg(feature = "model")]
mod enemy;
#[cfg(feature = "document")]
mod enrich;
#[cfg(feature = "document")]
mod enrich_derived;
#[cfg(feature = "document")]
mod enrich_inline;
#[cfg(feature = "model")]
mod event_export;
#[cfg(feature = "font")]
mod font;
mod gltf_read;
#[cfg(feature = "gui")]
mod gui_doc;
#[cfg(feature = "gui")]
mod gui_raster;
#[cfg(feature = "gui")]
mod map_stitch;
#[cfg(feature = "model")]
mod material_extras;
#[cfg(feature = "model")]
mod material_status_infection;
#[cfg(feature = "document")]
mod material_view;
#[cfg(all(feature = "document", feature = "model"))]
mod modding;
#[cfg(feature = "model")]
mod model;
#[cfg(feature = "model")]
mod model_blender;
#[cfg(feature = "model")]
mod model_edit;
#[cfg(feature = "model")]
mod model_enemy_colours;
#[cfg(feature = "model")]
mod model_import;
#[cfg(feature = "model")]
mod model_import_bounds;
#[cfg(feature = "model")]
mod model_skin;
#[cfg(feature = "model")]
mod models;
#[cfg(feature = "model")]
mod motion;
#[cfg(feature = "model")]
mod navmesh;
#[cfg(feature = "model")]
mod npc;
#[cfg(feature = "model")]
mod scene_placed;
#[cfg(feature = "shader")]
mod shader;
#[cfg(feature = "shader")]
#[expect(
    clippy::expect_used,
    reason = "synthetic shader fixture construction in tests"
)]
mod shader_bind;
#[cfg(feature = "shader")]
#[expect(
    clippy::expect_used,
    reason = "synthetic shader fixture construction in tests"
)]
mod shader_bind_extras;
#[cfg(feature = "shader")]
mod shader_bind_playout;
#[cfg(feature = "shader")]
#[expect(
    clippy::expect_used,
    reason = "synthetic shader fixture construction in tests"
)]
mod shader_bind_uniforms;
#[cfg(feature = "sound")]
mod sound;
#[cfg(feature = "sound")]
mod sound_import;
#[cfg(feature = "model")]
mod stage_layout_v82;
#[cfg(feature = "texture")]
mod texture;
#[cfg(feature = "model")]
mod texture_lookup;
