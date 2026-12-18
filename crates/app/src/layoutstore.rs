use prw_core::log::OrLog;
use prw_window::layout::LayoutStore;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, PoisonError};

type LayoutSlot = Arc<(Mutex<(Option<String>, bool)>, Condvar)>;

pub struct FileLayoutStore {
    file: PathBuf,
    slot: LayoutSlot,
}

impl FileLayoutStore {
    pub fn new(file: PathBuf) -> Self {
        let slot = Arc::new((Mutex::new((None::<String>, false)), Condvar::new()));
        let worker_slot = Arc::clone(&slot);
        let path = file.clone();
        std::thread::spawn(move || {
            let (lock, ready) = &*worker_slot;
            loop {
                let next = {
                    let mut guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
                    loop {
                        if let Some(json) = guard.0.take() {
                            break Some(json);
                        }
                        if guard.1 {
                            break None;
                        }
                        guard = ready.wait(guard).unwrap_or_else(PoisonError::into_inner);
                    }
                };
                let Some(json) = next else {
                    break;
                };
                write_atomic(&path, &json).or_log("window layout");
            }
        });
        Self { file, slot }
    }
}

impl LayoutStore for FileLayoutStore {
    fn read(&self) -> Option<String> {
        std::fs::read_to_string(&self.file).ok()
    }

    fn write(&self, json: String) {
        let (lock, ready) = &*self.slot;
        let mut guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
        guard.0 = Some(json);
        ready.notify_one();
    }
}

impl Drop for FileLayoutStore {
    fn drop(&mut self) {
        let (lock, ready) = &*self.slot;
        let mut guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
        guard.1 = true;
        ready.notify_all();
    }
}

fn write_atomic(file: &PathBuf, json: &str) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut own = file.clone().into_os_string();
    own.push(format!(".{}.tmp", std::process::id()));
    let own = PathBuf::from(own);
    let moved = std::fs::write(&own, json).and_then(|()| std::fs::rename(&own, file));
    if moved.is_err() {
        let _ = std::fs::remove_file(&own);
    }
    moved
}
