// `prw-dev run test-sweep <folder>` (src/cmds/testsweep.rs): a folder whose tests never built the sweep is left alone.
use prw_dev::cmds::testsweep::TestSweep;
use prw_dev::Error;
use std::fs;

#[test]
fn a_folder_with_no_built_sweep_says_nothing() {
    let dir = std::env::temp_dir().join(format!("test-sweep-none-{}", std::process::id()));
    fs::create_dir_all(dir.join("target/debug")).unwrap();
    let said = TestSweep::run(&dir, &[dir.to_string_lossy().into_owned()]);
    fs::remove_dir_all(&dir).unwrap();
    assert_eq!(said.unwrap(), "");
    assert!(
        matches!(TestSweep::run(&dir, &[]), Err(Error::Usage(_))),
        "no folder named: the usage line"
    );
}
