// `prw-dev run test-sweep <folder>` (src/cmds/testsweep.rs): a folder whose tests never built the sweep is left alone.
use prw_dev::cmds::testsweep::run;
use std::fs;

#[test]
fn a_folder_with_no_built_sweep_says_nothing() {
    let dir = std::env::temp_dir().join(format!("test-sweep-none-{}", std::process::id()));
    fs::create_dir_all(dir.join("target/debug")).unwrap();
    let said = run(&dir, &[dir.to_string_lossy().into_owned()]);
    fs::remove_dir_all(&dir).unwrap();
    assert_eq!(said, Ok(String::new()));
    assert!(run(&dir, &[]).is_err(), "no folder named: the usage line");
}
