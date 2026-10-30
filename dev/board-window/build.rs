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
    if let Some(sha) = stamp::newest(Path::new(&dir), "HEAD") {
        println!("cargo:rustc-env=BOARD_COMMIT={sha}");
    }
}
