use super::*;

#[test]
fn a_jira_with_no_site_is_its_own_fail_and_points_to_settings() {
    let root = std::env::temp_dir().join(format!("prw-jira-site-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("config.json"), "{}\n").unwrap();
    let said = Jira::credentials(&StateDir::new(root.clone())).err();
    let _ = fs::remove_dir_all(&root);
    let Some(Fail::NoSite(said)) = said else {
        panic!("no site is not a missing login");
    };
    assert!(said.contains("Settings › Jira"), "{said}");
}
