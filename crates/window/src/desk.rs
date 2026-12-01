use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};

pub trait Desk {
    fn copied_files(&self) -> Vec<PathBuf> {
        Vec::new()
    }

    fn pick_files(&self) -> Receiver<Vec<PathBuf>> {
        let (send, receive) = mpsc::channel();
        drop(send);
        receive
    }
}

pub struct NoDesk;

impl Desk for NoDesk {}
