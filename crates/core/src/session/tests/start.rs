use super::*;
use std::fs;

#[test]
fn bin_dir_resolves_host_without_pr_watch() {
    let root = std::env::temp_dir().join(format!("prw-start-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let empty = root.join("empty");
    let dev_home = root.join("dev-home");
    let dev_bin = dev_home.join("bin");
    fs::create_dir_all(&empty).unwrap();
    fs::create_dir_all(&dev_bin).unwrap();
    fs::write(dev_bin.join(host_exe_name()), b"").unwrap();

    assert!(has_tools(&dev_bin));
    assert!(!has_tools(&empty));
    assert_eq!(
        dev_bin_dir_from(Some(&dev_home), None),
        Some(dev_bin.clone())
    );
    assert_eq!(
        resolve_bin_dir(Some(&empty), None, Some(&dev_bin)),
        Some(dev_bin.clone())
    );
    assert_eq!(
        resolve_bin_dir(Some(&dev_bin), None, None),
        Some(dev_bin.clone())
    );

    let _ = fs::remove_dir_all(&root);
}
