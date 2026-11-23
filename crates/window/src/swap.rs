// An update swaps the app on disk: the program the app runs is another file at the same place. The running app sees it within
// seconds (a stat of its own program, no network) and tells the dashboard it leaves, so the dashboard opens the new one.
use eframe::egui::Context;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, SystemTime};

/// How often the app looks, as the Swift app did.
pub const EVERY: Duration = Duration::from_secs(2);

pub struct Swap;

impl Swap {
    /// Looks at `program` every `every` on a thread of its own; the receiver gets one `()` when the file is another one,
    /// and `wake` runs so a hidden window takes it. A file that is not there is a swap under way: it is looked at again.
    pub fn watch(program: PathBuf, every: Duration, wake: Context) -> Receiver<()> {
        let (told, swapped) = channel();
        let first = Self::stamp(&program);
        std::thread::spawn(move || loop {
            std::thread::sleep(every);
            match Self::stamp(&program) {
                Some(now) if Some(&now) != first.as_ref() => {
                    let _ = told.send(());
                    wake.request_repaint();
                    return;
                }
                _ => {}
            }
        });
        swapped
    }

    /// Which file is at `path`: its number on the disk and the time it was written. None while it is not there.
    fn stamp(path: &Path) -> Option<(u64, SystemTime)> {
        let meta = std::fs::metadata(path).ok()?;
        #[cfg(unix)]
        let number = std::os::unix::fs::MetadataExt::ino(&meta);
        #[cfg(not(unix))]
        let number = meta.len();
        Some((number, meta.modified().ok()?))
    }
}
