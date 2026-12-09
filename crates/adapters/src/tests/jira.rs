use super::*;

#[test]
fn a_jira_with_no_site_names_the_login_word_of_the_running_binary() {
    let root = std::env::temp_dir().join(format!("prw-jira-site-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("config.json"), "{}\n").unwrap();
    let said = Jira::credentials(&StateDir::new(root.clone())).err();
    let _ = fs::remove_dir_all(&root);
    let Some(Fail::NoLogin(said)) = said else {
        panic!("no site is no login");
    };
    let word = format!("`{} jira login`", Binary::name());
    assert!(said.contains(&word), "{said}");
}
