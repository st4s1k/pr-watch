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
