use super::{World, BUILDS_LOW_GB, HOUR, IDLE, LOW_GB};
use std::fs;
use std::path::Path;
use std::time::SystemTime;

pub(super) const BUILDS_GOAL_GB: f64 = 20.0;
pub(super) const MAIN_GOAL_GB: f64 = 40.0;

pub(super) struct Room {
    pub main: f64,
    pub builds: Option<f64>,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Need {
    main: bool,
    builds: bool,
}

impl Need {
    pub fn any(self) -> bool {
        self.main || self.builds
    }
}

impl Room {
    pub fn read(w: &dyn World, main_at: &Path) -> Room {
        Room {
            main: w.free_gb(main_at),
            builds: w.builds_free_gb(),
        }
    }

    pub fn builds_low(&self) -> bool {
        self.builds.is_some_and(|gb| gb < BUILDS_LOW_GB)
    }

    pub fn on_builds(target: &Path, disk: &Path) -> bool {
        let real = |path: &Path| fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        real(target).starts_with(real(disk))
    }

    fn need(&self, on_builds: bool) -> Need {
        Need {
            main: self.main < LOW_GB,
            builds: on_builds && self.builds_low(),
        }
    }

    pub fn why(
        &self,
        on_builds: bool,
        newest: Option<SystemTime>,
        now: SystemTime,
    ) -> Option<(String, Need)> {
        let idle = newest
            .map(|n| now.duration_since(n).map_or(0, |d| d.as_secs()))
            .filter(|i| *i >= IDLE);
        if let Some(idle) = idle {
            return Some((format!("idle {} h", idle / HOUR), Need::default()));
        }
        let need = self.need(on_builds);
        let why = match self.builds {
            Some(gb) if need.builds => format!("builds disk {gb:.0} GB free"),
            _ if need.main => format!("free disk {:.0} GB", self.main),
            _ => return None,
        };
        Some((why, need))
    }

    pub fn reached(&self, need: Need) -> bool {
        let builds = !need.builds || self.builds.is_none_or(|gb| gb >= BUILDS_GOAL_GB);
        builds && (!need.main || self.main >= MAIN_GOAL_GB)
    }
}
