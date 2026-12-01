use prw_core::store;

use super::*;

#[test]
fn pass_head_is_the_claims_head_only_for_its_own_session() {
    let dir = std::env::temp_dir().join(format!("prw-passhead-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut conn = store::open(&dir.join("pr-watch.db")).unwrap();
    let claim = Claim::new("s1", "aaaa111", "them", 1000);
    Claim::take(&mut conn, "orders#7", claim, false).unwrap();

    let head = |session| SessionWords::pass_head(&conn, "orders#7", session, 1000);
    assert_eq!(head("s1"), Some("aaaa111".into()));
    assert_eq!(head("s2"), None);
    assert_eq!(head(""), None);
    let _ = std::fs::remove_dir_all(&dir);
}
