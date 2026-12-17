use crate::cmds::files;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

pub struct TryLock;

impl TryLock {
    pub fn take(lock: &Path) -> bool {
        let _ = lock.parent().map(fs::create_dir_all);
        for _ in 0..2 {
            match fs::create_dir(lock) {
                Ok(()) => {
                    let _ = fs::write(lock.join("pid"), std::process::id().to_string());
                    return true;
                }
                Err(e) if e.kind() == ErrorKind::AlreadyExists && Self::dead(lock) => {
                    let _ = fs::remove_dir_all(lock);
                }
                Err(_) => return false,
            }
        }
        false
    }

    pub fn free(lock: &Path) {
        if fs::read_to_string(lock.join("pid"))
            .is_ok_and(|pid| pid.trim() == std::process::id().to_string())
        {
            let _ = fs::remove_dir_all(lock);
        }
    }

    pub fn dead(lock: &Path) -> bool {
        let Ok(pid) = fs::read_to_string(lock.join("pid")) else {
            return false;
        };
        pid.trim()
            .parse::<i32>()
            .is_ok_and(|p| p > 0 && !files::alive(p))
    }
}
