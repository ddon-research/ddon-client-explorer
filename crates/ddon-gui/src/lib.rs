//! The window over a Dragon's Dogma Online client: a client folder or one archive, its
//! resource tree with filters, and tabs showing a record as text, its class's fields, its
//! bytes and the resources it names.
//!
//! Everything here reads the client through the library's ports: the tree from the archive
//! index, a record's bytes from one read of its stored bytes when it is selected. The
//! composition root (the binary) holds the platform: the window, the file pickers, the fonts,
//! the cache file and the environment.
//!
//! - [`client`]: a client to open, and its index from the cache or the source.
//! - [`field_map`]: a map as the map screen draws it: its tiles a floor and its spots.
//! - [`tree`]: the tree's records, filters and rows.
//! - [`content`]: what the tabs show of a record.
//! - [`export_io`]: pure in-memory exporters and importers for all supported formats.
//! - [`handlers`]: interactive message/parameter tables, shader/material/effect inspectors, and 3D motion/camera/collision overlays.
//! - [`palette`]: the command palette's matches.
//! - [`picture`]: what the 2D tab shows of a texture or a font, and how it is viewed.
//! - [`model3d`]: what the 3D tab shows of a model or a collision, and its orbit camera.
//! - [`orbit`]: the 3D tab's camera, its turns, pans, flights and zoom within a box.
//! - [`sound`]: what the sound tab plays of a wave, a stream or a bank, and its player.
//! - [`state`]: the window's state and its jobs.
//! - [`steer`]: what a frame of mouse and keyboard input does to the 3D tab's camera.
//! - [`tabs`]: which content tabs a selected file shows.
//! - [`ui`]: the window drawn.
//! - [`ux`]: settings, selection history, bounded jobs, banners and shortcuts help.
//! - [`view3d`]: the 3D tab drawn on the window's graphics device.

mod changes_view;
pub mod client;
pub mod content;
pub mod edit;
pub mod export_io;
pub mod field_map;
pub mod handlers;
mod map2d;
pub mod model3d;
pub mod objects;
pub mod objects_panel;
mod objects_view;
pub mod orbit;
pub mod palette;
pub mod pick;
pub mod picture;
pub mod screen2d;
pub mod search;
pub mod sound;
pub mod stage_scene;
pub mod state;
pub mod steer;
pub mod tabs;
pub mod tree;
pub mod ui;
pub mod ux;
mod view2d;
pub mod view3d;
mod viewsound;
