//! The fake installer (brew, winget, the distro's): writes its arguments as one JSON line at the end of
//! `FAKE_INSTALLER_LOG` and ends well, installing nothing. While a file `installer-holds` sits beside that log, it waits
//! first (a check every 50 ms, 60 s at most), so a test can see the screen of a running installer.
use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;
use std::time::Duration;

use serde_json::Value;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(log) = std::env::var_os("FAKE_INSTALLER_LOG") {
        let hold = Path::new(&log).with_file_name("installer-holds");
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&log) {
            let _ = file.write_all(format!("{}\n", Value::from(args)).as_bytes());
        }
        for _ in 0..1200 {
            if !hold.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}
