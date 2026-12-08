use std::path::PathBuf;

use prw_types::computer::Computer;

const PLACES: [&str; 6] = [
    "/opt/homebrew/bin",
    "/usr/local/bin",
    "/home/linuxbrew/.linuxbrew/bin",
    "C:\\Program Files\\GitHub CLI",
    "C:\\Program Files\\Git\\cmd",
    "C:\\Program Files\\Docker\\Docker\\resources\\bin",
];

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
        places()
            .into_iter()
            .map(|folder| folder.join(format!("{name}{}", std::env::consts::EXE_SUFFIX)))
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
