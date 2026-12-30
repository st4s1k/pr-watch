use eframe::egui::Context;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{sync_channel, Receiver};
use std::time::{Duration, SystemTime};

pub const EVERY: Duration = Duration::from_secs(2);

pub struct Swap;

impl Swap {
    pub fn watch(program: PathBuf, every: Duration, wake: Context) -> Receiver<()> {
        let (told, swapped) = sync_channel(1);
        let first = Self::stamp(&program);
        std::thread::spawn(move || loop {
            std::thread::sleep(every);
            match Self::stamp(&program) {
                Some(now) if Some(&now) != first.as_ref() => {
                    if let Err(why) = told.send(()) {
                        tracing::debug!(%why, "swap watch: receiver dropped before signal");
                    }
                    wake.request_repaint();
                    return;
                }
                _ => {}
            }
        });
        swapped
    }

    fn stamp(path: &Path) -> Option<(u64, SystemTime)> {
        let meta = std::fs::metadata(path).ok()?;
        #[cfg(unix)]
        let number = std::os::unix::fs::MetadataExt::ino(&meta);
        #[cfg(not(unix))]
        let number = meta.len();
        Some((number, meta.modified().ok()?))
    }
}
