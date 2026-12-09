//! Window opener handle for sending client loads and status updates from worker threads.

use super::{Message, Repaint, Translating};
use crate::client::Client;
use std::sync::mpsc::Sender;

/// Sends a client to open into the window, from any thread.
#[derive(Clone)]
pub struct Opener {
    pub(crate) sender: Sender<Message>,
    pub(crate) repaint: Repaint,
}

impl Opener {
    fn send(&self, message: Message) {
        let _ = self.sender.send(message);
        (self.repaint)();
    }

    /// Opens `client` in the window.
    pub fn open(&self, client: Client) {
        self.send(Message::Open(Box::new(client)));
    }

    /// Reports a failure to open a client path in the window.
    pub fn fail(&self, why: String) {
        self.send(Message::OpenFailed(why));
    }

    /// Names the Text tab's messages with `translating`.
    pub fn translate(&self, translating: Translating) {
        self.send(Message::Translation(translating));
    }
}
