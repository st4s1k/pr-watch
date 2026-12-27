use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use prw_types::safefile::SafeFile;
use serde::{Deserialize, Serialize};

static TEMP_SEQ: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PrivateEntry {
    pub(crate) account: String,
    pub(crate) value: String,
}

impl fmt::Debug for PrivateEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PrivateEntry")
            .field("account", &self.account)
            .field("value", &"<redacted>")
            .finish()
    }
}

pub(crate) struct PrivateFiles<'a> {
    dir: &'a Path,
}

impl<'a> PrivateFiles<'a> {
    pub(crate) fn in_dir(dir: &'a Path) -> Self {
        Self { dir }
    }

    pub(crate) fn sanitize_name(name: &str) -> String {
        let clean: String = name
            .chars()
            .map(|ch| {
                if ch.is_ascii_alphanumeric() || ch == '.' || ch == '-' {
                    ch
                } else {
                    '_'
                }
            })
            .collect();
        if clean.is_empty() || clean == "." || clean == ".." {
            "_".to_string()
        } else {
            clean
        }
    }

    fn path(&self, key: &str) -> PathBuf {
        self.dir.join(Self::sanitize_name(key))
    }

    pub(crate) fn read_entry(&self, key: &str) -> Option<PrivateEntry> {
        let text = fs::read_to_string(self.path(key)).ok()?;
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return None;
        }
        if let Ok(entry) = serde_json::from_str::<PrivateEntry>(trimmed) {
            if !entry.account.is_empty() && !entry.value.is_empty() {
                return Some(entry);
            }
        }
        Some(PrivateEntry {
            account: key.to_string(),
            value: trimmed.to_string(),
        })
    }

    pub(crate) fn read(&self, key: &str) -> Option<String> {
        self.read_entry(key).map(|entry| entry.value)
    }

    pub(crate) fn remove(&self, key: &str) -> io::Result<()> {
        match fs::remove_file(self.path(key)) {
            Ok(()) => Ok(()),
            Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(why) => Err(why),
        }
    }

    pub(crate) fn write(&self, key: &str, body: &str) -> io::Result<()> {
        let encoded = serde_json::to_string(&PrivateEntry {
            account: key.to_string(),
            value: body.to_string(),
        })
        .map_err(io::Error::other)?;
        SafeFile::create_private_dir(self.dir)?;
        let clean = Self::sanitize_name(key);
        let target = self.dir.join(&clean);
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let temp = self
            .dir
            .join(format!(".tmp-{clean}-{}-{seq}", std::process::id()));
        if let Err(why) =
            Self::write_temp(&temp, &encoded).and_then(|()| fs::rename(&temp, &target))
        {
            if let Err(rm) = fs::remove_file(&temp) {
                if rm.kind() != io::ErrorKind::NotFound {
                    tracing::warn!(path = %temp.display(), why = %rm, "could not remove temp token file");
                }
            }
            return Err(why);
        }
        Ok(())
    }

    fn write_temp(path: &Path, body: &str) -> io::Result<()> {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
            options.mode(0o600);
            let mut file = options.open(path)?;
            file.set_permissions(fs::Permissions::from_mode(0o600))?;
            file.write_all(body.as_bytes())?;
            file.flush()
        }
        #[cfg(windows)]
        {
            let mut file = options.open(path)?;
            file.write_all(body.as_bytes())?;
            file.flush()?;
            drop(file);
            SafeFile::set_owner_only_acl(path, false)
        }
        #[cfg(all(not(unix), not(windows)))]
        {
            let mut file = options.open(path)?;
            file.write_all(body.as_bytes())?;
            file.flush()
        }
    }

    pub(crate) fn list(&self) -> Vec<String> {
        let Ok(entries) = fs::read_dir(self.dir) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .flatten()
            .filter(|entry| entry.path().is_file())
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                (!name.starts_with('.')).then_some(name)
            })
            .collect();
        names.sort();
        names
    }
}
