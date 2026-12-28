use crate::desk::Desk;
use rfd::AsyncFileDialog;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;

pub struct SystemDesk;

impl Desk for SystemDesk {
    fn copied_files(&self) -> Vec<PathBuf> {
        arboard::Clipboard::new()
            .and_then(|mut clipboard| clipboard.get().file_list())
            .unwrap_or_default()
    }

    fn pick_files(&self) -> Receiver<Vec<PathBuf>> {
        let (send, receive) = mpsc::sync_channel(1);
        let picked = AsyncFileDialog::new().pick_files();
        thread::spawn(move || {
            let paths = pollster::block_on(picked)
                .unwrap_or_default()
                .iter()
                .map(|file| file.path().to_path_buf())
                .collect();
            if let Err(why) = send.send(paths) {
                tracing::debug!(%why, "file picker receiver dropped");
            }
        });
        receive
    }
}
