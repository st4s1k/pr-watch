use super::*;

#[test]
fn owner_is_readable_while_the_lock_is_held_and_cleared_when_emptied() {
    let dir = std::env::temp_dir().join(format!("prw-filelock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let lock_path = dir.join("rebase.lock");

    let mut held = FileLock::wait(&lock_path).unwrap();
    held.name_owner("orders#168");
    assert_eq!(FileLock::owner(&lock_path), "orders#168");

    held.name_owner("");
    assert_eq!(FileLock::owner(&lock_path), "");

    drop(held);
    let _ = std::fs::remove_dir_all(&dir);
}
