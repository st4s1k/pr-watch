use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub struct RunHome {
    dir: PathBuf,
}

impl RunHome {
    pub const PREFIX: &'static str = "prw-run-home-";

    pub fn root() -> PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(Path::to_path_buf))
            .unwrap_or_else(std::env::temp_dir)
    }

    pub fn make(root: &Path, owner: u32) -> io::Result<RunHome> {
        let dir = root.join(format!("{}{owner}", Self::PREFIX));
        if let Err(why) = fs::remove_dir_all(&dir) {
            if why.kind() != io::ErrorKind::NotFound {
                return Err(why);
            }
        }
        fs::create_dir_all(&dir)?;
        fs::write(
            dir.join(".gitconfig"),
            "[user]\n\tname = Test Author\n\temail = test@example.com\n",
        )?;
        Ok(RunHome { dir })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn env(
        &self,
        real: Option<&Path>,
        cargo_home: Option<OsString>,
        rustup_home: Option<OsString>,
    ) -> Vec<(&'static str, OsString)> {
        let mut pairs = vec![
            ("HOME", self.dir.clone().into_os_string()),
            ("USERPROFILE", self.dir.clone().into_os_string()),
        ];
        let kept = [
            ("CARGO_HOME", cargo_home, ".cargo"),
            ("RUSTUP_HOME", rustup_home, ".rustup"),
        ];
        for (name, set, folder) in kept {
            let value = set
                .filter(|value| !value.is_empty())
                .or_else(|| real.map(|real| real.join(folder).into_os_string()));
            pairs.extend(value.map(|value| (name, value)));
        }
        pairs
    }
}
