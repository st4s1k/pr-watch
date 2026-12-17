use super::{World, BUILDS_LOW_GB, HOUR, IDLE, LOW_GB};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub(super) const BUILDS_GOAL_GB: f64 = 20.0;
pub(super) const MAIN_GOAL_GB: f64 = 40.0;

pub(super) struct Room {
    pub main: f64,
    pub builds: Option<f64>,
}

impl Room {
    pub fn read(w: &dyn World, places: &[PathBuf]) -> Room {
        Room {
            main: places.first().map_or(100.0, |p| w.free_gb(p)),
            builds: w.builds_free_gb(),
        }
    }

    pub fn builds_low(&self) -> bool {
        self.builds.is_some_and(|gb| gb < BUILDS_LOW_GB)
    }

    pub fn on_builds(target: &Path, disk: &Path) -> bool {
        target.starts_with(disk)
    }

    pub fn why(
        &self,
        on_builds: bool,
        newest: Option<SystemTime>,
        now: SystemTime,
    ) -> Option<(String, bool)> {
        let idle = newest
            .map(|n| now.duration_since(n).map_or(0, |d| d.as_secs()))
            .filter(|i| *i >= IDLE);
        if let Some(idle) = idle {
            return Some((format!("idle {} h", idle / HOUR), false));
        }
        if on_builds {
            return self
                .builds
                .filter(|gb| *gb < BUILDS_LOW_GB)
                .map(|gb| (format!("builds disk {gb:.0} GB free"), true));
        }
        (self.main < LOW_GB).then(|| (format!("free disk {:.0} GB", self.main), true))
    }

    pub fn reached(&self, on_builds: bool) -> bool {
        if on_builds {
            self.builds.is_none_or(|gb| gb >= BUILDS_GOAL_GB)
        } else {
            self.main >= MAIN_GOAL_GB
        }
    }
}
