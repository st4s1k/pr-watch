use std::collections::BTreeSet;
use std::path::Path;

use super::{System, UpdateSystem};

#[allow(clippy::disallowed_methods)]
fn release_top_names() -> BTreeSet<String> {
    let listed = std::process::Command::new("bash")
        .args(["bin/build-app.sh", "--list"])
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.."))
        .output()
        .expect("build-app.sh runs");
    assert!(
        listed.status.success(),
        "{}",
        String::from_utf8_lossy(&listed.stderr)
    );
    String::from_utf8(listed.stdout)
        .expect("a list of names")
        .lines()
        .filter_map(|file| file.split('/').next())
        .map(String::from)
        .collect()
}

#[test]
fn every_top_name_of_a_release_is_known_on_linux_and_windows() {
    let names = release_top_names();
    assert!(names.contains("CHANGELOG.md"), "{names:?}");
    for system in [System::Linux, System::Windows] {
        let unknown: Vec<&String> = names
            .iter()
            .filter(|name| !system.knows_top_entry(name))
            .collect();
        assert!(
            unknown.is_empty(),
            "{system:?} would refuse the next update over {unknown:?}"
        );
    }
}
