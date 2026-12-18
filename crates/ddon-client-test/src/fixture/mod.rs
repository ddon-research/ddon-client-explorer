//! Files written with the schema for the tests: no game file is committed.

pub mod archive;
#[cfg(feature = "model")]
pub mod camera_lists;
pub mod collision;
#[cfg(feature = "model")]
pub mod colour;
pub mod event;
pub mod gui;
pub mod gui_screen;
pub mod model;
#[cfg(feature = "model")]
pub mod model_import;
#[cfg(feature = "model")]
pub mod motion_gltf;
#[cfg(feature = "model")]
pub mod motion_lists;
pub mod shader;
pub mod stage;
pub mod start_pos;
