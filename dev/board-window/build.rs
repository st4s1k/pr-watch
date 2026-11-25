// Stamps the program with the commit it is built from (BOARD_COMMIT, stamp.rs), so the window can tell when main has
// newer program code. A failed build never reaches the stamp.
#[allow(dead_code)]
#[path = "src/stamp.rs"]
mod stamp;
use std::path::Path;

fn main() {
    let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
    for path in stamp::BUILT_FROM {
        if Path::new(&dir).join(path).exists() {
            println!("cargo:rerun-if-changed={path}"); // only paths that exist: a missing one reruns every build
        }
    }
    // and after each commit: a build before the commit would else keep the older stamp, and Restart to update would
    // show again after every restart (the maintainer, 2026-10-31: "I press this and it restarts and button appears again")
    let head_log = std::process::Command::new("git")
        .args([
            "-C",
            &dir,
            "rev-parse",
            "--path-format=absolute",
            "--git-path",
            "logs/HEAD",
        ])
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|p| Path::new(p).exists());
    if let Some(log) = head_log {
        println!("cargo:rerun-if-changed={log}");
    }
    if let Some(sha) = stamp::Stamp::newest(Path::new(&dir), "HEAD") {
        println!("cargo:rustc-env=BOARD_COMMIT={sha}");
    }
}
