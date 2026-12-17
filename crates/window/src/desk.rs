use std::path::PathBuf;
use std::sync::mpsc::Receiver;

pub trait Desk {
    fn copied_files(&self) -> Vec<PathBuf> {
        Vec::new()
    }

    fn pick_files(&self) -> Receiver<Vec<PathBuf>> {
        crate::prw::never()
    }
}

pub struct NoDesk;

impl Desk for NoDesk {}
