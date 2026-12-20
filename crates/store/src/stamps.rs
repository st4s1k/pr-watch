use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const FOLDER: &str = "prw-fetched";

pub(crate) struct Stamps(PathBuf);

impl Stamps {
    pub(crate) fn of(clone: &Path) -> Stamps {
        Stamps(clone.join(".git").join(FOLDER))
    }

    pub(crate) fn dest(spec: &str) -> &str {
        spec.split_once(':').map_or(spec, |(_, to)| to)
    }

    fn file(&self, key: &str) -> PathBuf {
        self.0.join(key.replace('/', "%2F"))
    }

    pub(crate) fn age(&self, key: &str) -> Option<Duration> {
        fs::metadata(self.file(key))
            .and_then(|stamp| stamp.modified())
            .ok()
            .and_then(|at| SystemTime::now().duration_since(at).ok())
    }

    pub(crate) fn younger(&self, key: &str) -> bool {
        let fresh = Duration::from_secs(u64::from(prw_types::clock::READ_FRESH));
        self.age(key).is_some_and(|age| age < fresh)
    }

    pub(crate) fn touch(&self, key: &str, at: SystemTime) {
        let _ = fs::create_dir(&self.0);
        if let Ok(stamp) = fs::File::create(self.file(key)) {
            let _ = stamp.set_modified(at);
        }
    }
}
