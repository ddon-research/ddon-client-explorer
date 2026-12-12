//! The workspace-hack: no code, only dependencies. It depends on each third-party crate the
//! workspace builds with different features in different builds, with the union of those
//! features, so every build of every crate unifies them (`.config/hakari.toml`,
//! `cargo hakari generate`).
