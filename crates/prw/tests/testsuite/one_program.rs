//! `prw`'s tests stay one program: a top-level `.rs` file in `crates/prw/tests` would be a second one.

use std::path::Path;

#[test]
fn no_other_top_level_test_file_beside_the_testsuite_folder() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let strays: Vec<String> = std::fs::read_dir(&tests)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".rs"))
        .collect();
    assert!(
        strays.is_empty(),
        "{strays:?} in crates/prw/tests would be its own test program (macOS checks each one, minutes apiece): \
         move each into crates/prw/tests/testsuite/ and add a `mod` line to its main.rs"
    );
}
