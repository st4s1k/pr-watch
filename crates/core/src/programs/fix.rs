use std::path::{Path, PathBuf};

use prw_types::computer::Computer;

const PLACES: [&str; 6] = [
    "/opt/homebrew/bin",
    "/usr/local/bin",
    "/home/linuxbrew/.linuxbrew/bin",
    "C:\\Program Files\\GitHub CLI",
    "C:\\Program Files\\Git\\cmd",
    "C:\\Program Files\\Docker\\Docker\\resources\\bin",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookupOs {
    Macos,
    Linux,
    Windows,
}

impl LookupOs {
    pub const fn current() -> Self {
        if cfg!(target_os = "windows") {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::Macos
        } else {
            Self::Linux
        }
    }

    pub const fn suffixes(self) -> &'static [&'static str] {
        match self {
            Self::Windows => &[".exe", ".cmd"],
            Self::Macos | Self::Linux => &[""],
        }
    }
}

pub struct LookupEnv<'a> {
    pub os: LookupOs,
    pub home: Option<&'a Path>,
    pub appdata: Option<&'a Path>,
    pub local_appdata: Option<&'a Path>,
}

impl LookupEnv<'_> {
    pub fn binary_candidates(&self, name: &str, extra_home_dirs: &[&str]) -> Vec<PathBuf> {
        let mut dirs = Vec::new();
        if let Some(home) = self.home {
            dirs.push(home.join(".local").join("bin"));
            for rel in extra_home_dirs {
                let mut path = home.to_path_buf();
                for part in rel.split('/') {
                    path.push(part);
                }
                if !dirs.contains(&path) {
                    dirs.push(path);
                }
            }
        }
        match self.os {
            LookupOs::Macos => {
                dirs.push(PathBuf::from("/opt/homebrew/bin"));
                dirs.push(PathBuf::from("/usr/local/bin"));
            }
            LookupOs::Linux => {
                dirs.push(PathBuf::from("/usr/local/bin"));
                dirs.push(PathBuf::from("/home/linuxbrew/.linuxbrew/bin"));
            }
            LookupOs::Windows => {
                if let Some(appdata) = self.appdata {
                    dirs.push(appdata.join("npm"));
                }
                if let Some(local) = self.local_appdata {
                    dirs.push(local.join("Microsoft").join("WinGet").join("Links"));
                }
            }
        }
        let mut out = Vec::new();
        for dir in dirs {
            for suffix in self.os.suffixes() {
                let candidate = dir.join(format!("{name}{suffix}"));
                if !out.contains(&candidate) {
                    out.push(candidate);
                }
            }
        }
        out
    }
}

pub fn current_binary_candidates(name: &str, extra_home_dirs: &[&str]) -> Vec<PathBuf> {
    let home = Computer::user_dir();
    let appdata = std::env::var_os("APPDATA").map(PathBuf::from);
    let local_appdata = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    LookupEnv {
        os: LookupOs::current(),
        home: home.as_deref(),
        appdata: appdata.as_deref(),
        local_appdata: local_appdata.as_deref(),
    }
    .binary_candidates(name, extra_home_dirs)
}

pub struct Fix {
    pub command: Option<Vec<String>>,
    pub link: &'static str,
}

impl Fix {
    pub fn text(&self) -> String {
        self.command
            .as_ref()
            .map_or_else(|| self.link.to_string(), |command| command.join(" "))
    }
}

pub fn find(name: &str) -> Option<PathBuf> {
    which::which(name).ok().or_else(|| {
        let suffixes = LookupOs::current().suffixes();
        places()
            .into_iter()
            .flat_map(|folder| {
                suffixes
                    .iter()
                    .map(move |suffix| folder.join(format!("{name}{suffix}")))
            })
            .find(|place| place.is_file())
    })
}

fn places() -> Vec<PathBuf> {
    if let Some(given) = std::env::var_os("PRW_PLACES") {
        return std::env::split_paths(&given).collect();
    }
    let user = Computer::user_dir().map(|home| home.join(".local").join("bin"));
    PLACES.iter().map(PathBuf::from).chain(user).collect()
}
