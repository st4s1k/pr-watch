use super::*;
use crate::stages::Stages;

#[test]
fn stages_only_marks_session_state_running_while_its_session_lives() {
    let dir = std::env::temp_dir().join(format!("prw-card-map-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let conn = prw_store::store::open(&dir.join("pr-watch.db")).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    conn.write(|tx| tx.exec(
        "INSERT INTO states (tbl, key, state, version, since, \"by\", why, owner_job, parked)
         VALUES ('pr', 'orders#167', 'fixing', 9, 1000, 'app', 'findings read in the picture', 'fix-orders#167-9', 0)",
        [],
    ))
    .unwrap();
    let got = Which::Pr
        .map(&conn, &reg, "orders#167", false)
        .unwrap()
        .unwrap();
    assert_eq!(got["now"]["running"], false, "{got}");
    let stages = Stages::of(&got, &reg, 1000).unwrap();
    assert_eq!(stages["tone"], "waits", "{stages}");

    conn.write(|tx| tx.exec(
        "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, began)
         VALUES ('ORD-5-orders-167-fix', 'fix', 'ORD-5', 'orders#167', 'fix-orders#167-9', 'h', '', 1, 'working', 1)",
        [],
    ))
    .unwrap();
    let got = Which::Pr
        .map(&conn, &reg, "orders#167", false)
        .unwrap()
        .unwrap();
    assert_eq!(got["now"]["running"], true, "{got}");
    let stages = Stages::of(&got, &reg, 1000).unwrap();
    assert_eq!(stages["tone"], "run", "{stages}");
    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}
