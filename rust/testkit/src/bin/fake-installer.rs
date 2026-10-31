//! The fake installer (brew, winget, the distro's): writes its arguments as one JSON line at the end of
//! `FAKE_INSTALLER_LOG` and ends well, installing nothing.
use std::fs::OpenOptions;
use std::io::Write;

use serde_json::Value;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(log) = std::env::var_os("FAKE_INSTALLER_LOG") {
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log) {
            let _ = file.write_all(format!("{}\n", Value::from(args)).as_bytes());
        }
    }
}
