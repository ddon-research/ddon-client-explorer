//! Conformance of the archives' entries read through the client's archives on the real client folder `DDON_CLIENT_DIR` names (its
//! `nativePC/rom`). Each family's own checks are in its module. Without the folder each test
//! reports `unavailable` and checks nothing.
//!
//! A test that walks the folder's files is a milestone row, `#[ignore = "milestone: …"]` with
//! what it walks: it runs only when the whole suite does. The other rows read named files.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

/// What the families share, from the test kit.
mod support {
    pub(crate) use ddon_client_test::conformance::*;
}

/// The families, each a module of its own.
macro_rules! families {
    ($($family:ident),* $(,)?) => {
        $(mod $family;)*
    };
}

families!(edit, effect_list, stage,);
