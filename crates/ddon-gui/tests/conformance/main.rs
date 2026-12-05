//! Conformance of the window's state on the real client folder `DDON_CLIENT_DIR` names. Without
//! the folder each test reports `unavailable` and checks nothing.

#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod window;
