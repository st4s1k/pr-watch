use std::path::Path;

use super::Memory;
use crate::store;

#[test]
fn a_closed_group_fold_is_kept_and_read_back() {
    let conn = store::open(Path::new(":memory:")).expect("an in-memory db");
    let memory = Memory::on(&conn);
    assert_eq!(memory.kept_group_fold("API-7"), None, "never pressed");

    memory.keep_group_fold("API-7", false, 100).unwrap();
    assert_eq!(memory.kept_group_fold("API-7"), Some(false));
    assert_eq!(memory.kept_group_fold("API-8"), None, "one key per group");

    memory.keep_group_fold("API-7", true, 200).unwrap();
    assert_eq!(
        memory.kept_group_fold("API-7"),
        Some(true),
        "the last press"
    );
}
