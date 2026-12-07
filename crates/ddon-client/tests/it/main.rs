//! ddon-client's integration tests in one binary: a module per family of tests, and the
//! helpers they share.

mod montage_builder;
#[expect(
    clippy::expect_used,
    reason = "the helpers fail the test through expect"
)]
mod motion_builder;
#[expect(
    clippy::expect_used,
    reason = "the helpers fail the test through expect"
)]
mod placed;

mod archive_index;
mod archive_list;
mod body_edit;
mod browser_font;
mod camera_list;
mod catalog;
mod char_param_enemy;
mod character_edit;
mod character_edit_colors;
mod character_edit_textures;
mod collision;
mod container_archive;
mod container_slice;
mod container_table;
mod container_verify;
mod counted_lists;
mod deform_weight_map;
mod deps;
mod edit_stage;
mod effect;
mod effect_2d;
mod effect_strip;
mod enemy;
mod enrich;
mod enrich_messages;
mod enrich_resources;
mod event_list;
mod face_edit;
mod field_area;
mod framed;
mod framed_shapes;
mod free_f32_tbl;
mod grass;
mod grass_wind;
mod gui;
mod gui_deps;
mod gui_font;
mod gui_icon_info;
mod gui_message_keys;
mod gui_scene;
mod gui_scene_adjust;
mod item_list;
mod language_res_id;
mod layout_group;
mod linkage_enemy;
mod location;
mod map;
mod material;
mod material_keys;
mod material_named;
mod material_state;
mod model;
mod model_vertex;
mod montage;
mod montage_color;
mod montage_em;
mod montage_parts;
mod motion_codec;
mod motion_list;
mod motion_relayout;
mod my_room;
mod names;
mod navigation;
mod npc_edit;
mod npc_ledger_list;
mod npc_motion_set;
mod obj_collision;
mod occluder;
mod om_param;
mod parts_display;
mod parts_info;
mod pawn_ai;
mod plant_tree;
mod pose;
mod rigid_body;
mod rtable;
mod scheduler;
mod scheduler_document;
mod scheduler_tracks;
mod server_catalog;
mod shader;
mod shader_hlsl;
mod shader_package;
mod shader_pick;
mod shader_states;
mod sky;
mod sound;
mod sound_eq;
mod sound_hit_info;
mod sound_request;
mod sound_reverb;
mod sound_set;
mod sound_source_ogg;
mod sound_sub_mixer;
mod stage_adjoin;
mod stage_connect;
mod stage_custom;
mod stage_info;
mod stage_layout;
mod stage_list;
mod stamina_dec_tbl;
mod start_pos;
mod swing_model;
mod tbl2;
mod text;
mod texture;
mod think_data;
mod tiny_chain;
mod vibration;
mod wave_chunks;
mod weather_info;
mod xfs;
mod zone;
