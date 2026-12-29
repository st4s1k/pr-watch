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
        if let Err(why) = fs::create_dir(&self.0) {
            if why.kind() != std::io::ErrorKind::AlreadyExists {
                tracing::warn!(path = %self.0.display(), %why, "could not create fetch stamps directory");
                return;
            }
        }
        let path = self.file(key);
        match fs::File::create(&path) {
            Ok(stamp) => {
                if let Err(why) = stamp.set_modified(at) {
                    tracing::warn!(path = %path.display(), %why, "could not set fetch stamp mtime");
                }
            }
            Err(why) => {
                tracing::warn!(path = %path.display(), %why, "could not create fetch stamp");
            }
        }
    }
}
