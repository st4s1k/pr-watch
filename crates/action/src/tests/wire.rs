use super::*;

fn args(raw: &[&str]) -> Args {
    let raw: Vec<String> = raw.iter().copied().map(String::from).collect();
    Args::parse(&raw).expect("the flags")
}

#[test]
fn a_state_dir_flag_with_no_folder_after_it_is_refused_by_name() {
    let refused = args(&["read", "--state-dir"])
        .state_dir()
        .expect_err("a bare --state-dir is refused");
    assert_eq!(refused.code, 2, "{refused}");
    assert_eq!(refused.line, "--state-dir needs a folder");
}

#[test]
fn a_state_dir_flag_with_an_empty_folder_is_refused_by_name() {
    let refused = args(&["read", "--state-dir", ""])
        .state_dir()
        .expect_err("an empty --state-dir is refused");
    assert_eq!(refused.code, 2, "{refused}");
    assert_eq!(refused.line, "--state-dir needs a folder");
}

#[test]
fn a_state_dir_flag_with_a_folder_names_that_folder() {
    let folder = std::env::temp_dir().join("x");
    let found = args(&["read", "--state-dir", folder.to_str().expect("a name")])
        .state_dir()
        .expect("a folder");
    assert_eq!(found, StateDir::new(folder));
}

#[test]
fn no_state_dir_flag_finds_the_folder_as_before() {
    let found = args(&["read"]).state_dir().expect("the usual folder");
    assert_eq!(Ok(found), StateDir::find(None));
}
