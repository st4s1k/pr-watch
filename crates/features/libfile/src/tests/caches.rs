use std::path::Path;

use super::*;

#[test]
fn a_read_finds_the_home_when_only_userprofile_is_set() {
    let home = std::env::temp_dir().join(format!("prw-userprofile-{}", std::process::id()));
    std::env::remove_var("HOME");
    std::env::set_var("USERPROFILE", &home);
    let found = here().ok().map(|(found, _)| found);
    assert_eq!(found.as_deref(), Some(Path::new(&home)));
}
