use std::fs::{self, File, TryLockError};
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const AWAY: [&str; 4] = ["away", "night", "remote", "backpack"];
const FIRST_EXTRA: usize = 2;
const LOOK_MS: u128 = 20;
const LOOK_SPREAD_MS: u128 = 81;

pub struct Slots {
    pub dir: PathBuf,
    pub count: usize,
}

impl Slots {
    pub fn count_for(mode: Option<&str>, cores: usize) -> usize {
        match mode {
            Some(mode) if AWAY.contains(&mode) => cores.max(1),
            _ => (cores / 2).max(1),
        }
    }

    pub fn first_count(count: usize) -> usize {
        count + FIRST_EXTRA
    }

    pub fn mode_in(text: &str) -> Option<String> {
        let after = text.split_once("\"mode\"")?.1.trim_start();
        let value = after.strip_prefix(':')?.trim_start().strip_prefix('"')?;
        Some(value.split_once('"')?.0.to_string())
    }

    pub fn here() -> Slots {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        let dir = std::env::var_os("PRW_RUSTC_SLOT_DIR")
            .map_or_else(|| home.join(".cargo/prw-rustc-slots"), PathBuf::from);
        let count = std::env::var("PRW_RUSTC_SLOTS")
            .ok()
            .and_then(|n| n.parse().ok())
            .unwrap_or_else(|| {
                let mode = fs::read_to_string(home.join(".pr-watch/dev-mode.json"))
                    .ok()
                    .and_then(|text| Self::mode_in(&text));
                let cores = std::thread::available_parallelism().map_or(2, usize::from);
                Self::count_for(mode.as_deref(), cores)
            });
        let count = if std::env::var_os("PRW_FIRST").is_some_and(|first| first == "1") {
            Self::first_count(count)
        } else {
            count
        };
        Slots { dir, count }
    }

    pub fn take(&self) -> Option<File> {
        fs::create_dir_all(&self.dir).ok()?;
        let mut files: Vec<File> = (0..self.count)
            .filter_map(|index| {
                File::options()
                    .create(true)
                    .write(true)
                    .truncate(false)
                    .open(self.dir.join(index.to_string()))
                    .ok()
            })
            .collect();
        loop {
            if files.is_empty() {
                return None;
            }
            for index in 0..files.len() {
                match files[index].try_lock() {
                    Ok(()) => return Some(files.swap_remove(index)),
                    Err(TryLockError::WouldBlock) => {}
                    Err(TryLockError::Error(_)) => return None,
                }
            }
            std::thread::sleep(Self::look());
        }
    }

    fn look() -> Duration {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos());
        let spread = (nanos / 1000 + u128::from(std::process::id())) % LOOK_SPREAD_MS;
        Duration::from_millis(u64::try_from(LOOK_MS + spread).unwrap_or(100))
    }
}
