use std::path::PathBuf;

pub struct Place;

impl Place {
    pub fn whole(unix_path: &str) -> PathBuf {
        if cfg!(windows) {
            PathBuf::from(format!("C:{}", unix_path.replace('/', "\\")))
        } else {
            PathBuf::from(unix_path)
        }
    }

    pub fn temp_env(folder: &str) -> [(&'static str, &str); 3] {
        ["TMPDIR", "TEMP", "TMP"].map(|name| (name, folder))
    }
}
