
#![deny(clippy::all, clippy::if_not_else, clippy::enum_glob_use)]
use std::ffi::c_void;
use std::io::{ErrorKind, Result};
use std::sync::mpsc::{self, Receiver};

use sctk::reexports::calloop::channel::{self, Sender};
use sctk::reexports::client::Connection;
use sctk::reexports::client::backend::Backend;

mod mime;
mod state;
mod worker;

pub struct Clipboard {
    request_sender: Sender<worker::Command>,
    request_receiver: Receiver<Result<Vec<u8>>>,
    clipboard_thread: Option<std::thread::JoinHandle<()>>,
}

impl Clipboard {
    pub unsafe fn new(display: *mut c_void) -> Self {
        let backend = unsafe { Backend::from_foreign_display(display.cast()) };
        let connection = Connection::from_backend(backend);

        // Create channel to send data to clipboard thread.
        let (request_sender, rx_chan) = channel::channel();
        // Create channel to get data from the clipboard thread.
        let (clipboard_reply_sender, request_receiver) = mpsc::channel();

        let name = String::from("smithay-clipboard");
        let clipboard_thread = worker::spawn(name, connection, rx_chan, clipboard_reply_sender);

        Self { request_receiver, request_sender, clipboard_thread }
    }

    pub fn load(&self) -> Result<String> {
        let text = self.request(worker::Command::Load(state::Load::Text))?;
        String::from_utf8(text).map_err(|err| std::io::Error::new(ErrorKind::InvalidData, err))
    }

    pub fn load_mime(&self, mime: &str, limit: usize) -> Result<Vec<u8>> {
        self.request(worker::Command::Load(state::Load::Bytes { mime: mime.to_owned(), limit }))
    }

    fn request(&self, command: worker::Command) -> Result<Vec<u8>> {
        let _ = self.request_sender.send(command);

        if let Ok(reply) = self.request_receiver.recv() {
            reply
        } else {
            // The clipboard thread is dead, however we shouldn't crash downstream, so
            // propogating an error.
            Err(std::io::Error::other("clipboard is dead."))
        }
    }

    pub fn store<T: Into<String>>(&self, text: T) {
        let request = worker::Command::Store(text.into());
        let _ = self.request_sender.send(request);
    }

    pub fn load_primary(&self) -> Result<String> {
        let text = self.request(worker::Command::LoadPrimary)?;
        String::from_utf8(text).map_err(|err| std::io::Error::new(ErrorKind::InvalidData, err))
    }

    pub fn store_primary<T: Into<String>>(&self, text: T) {
        let request = worker::Command::StorePrimary(text.into());
        let _ = self.request_sender.send(request);
    }
}

impl Drop for Clipboard {
    fn drop(&mut self) {
        // Shutdown smithay-clipboard.
        let _ = self.request_sender.send(worker::Command::Exit);
        if let Some(clipboard_thread) = self.clipboard_thread.take() {
            let _ = clipboard_thread.join();
        }
    }
}
