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

#[test]
fn stages_now_words_shows_concrete_wait_context_without_state_owner_stutter() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let dir = std::env::temp_dir().join(format!("prw-card-map-waits-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let conn = prw_store::store::open(&dir.join("pr-watch.db")).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);

    let checks_pic = prw_pr::picture::Picture {
        key: "orders#10".into(),
        mine: true,
        checks: prw_pr::picture::Checks {
            pending: 2,
            ..Default::default()
        },
        ..Default::default()
    };
    let approval_pic = prw_pr::picture::Picture {
        key: "orders#11".into(),
        mine: true,
        requested: vec![
            "ann".into(),
            "bo".into(),
            "cy".into(),
            "di".into(),
            "ed".into(),
        ],
        asks: ["ann", "bo", "cy", "di", "ed"]
            .into_iter()
            .map(|login| prw_pr::picture::AskEvent {
                login: login.into(),
                at: "2026-12-14T10:53:00Z".into(),
                removed: false,
            })
            .collect(),
        ..Default::default()
    };
    let ready_pic = prw_pr::picture::Picture {
        key: "orders#12".into(),
        mine: true,
        approvals: 1,
        ..Default::default()
    };

    for (key, state, pic) in [
        ("orders#10", "checks_running", &checks_pic),
        ("orders#11", "waits_for_approval", &approval_pic),
        ("orders#12", "ready_to_merge", &ready_pic),
    ] {
        prw_store::keep::Keep::on(&conn)
            .put_picture(PR, key, 1000, &serde_json::to_string(pic).unwrap())
            .unwrap();
        conn.write(|tx| {
            tx.exec(
                "INSERT INTO states (tbl, key, state, version, since, \"by\", why, owner_job, parked)
                 VALUES ('pr', ?1, ?2, 1, 1000, 'app', 'read', '', 0)",
                prw_store::store::params![key, state],
            )
        })
        .unwrap();
    }

    let checks = Which::Pr
        .map(&conn, &reg, "orders#10", false)
        .unwrap()
        .unwrap();
    assert_eq!(checks["now"]["label"], "Checks running");
    assert_eq!(checks["now"]["words"], "2 checks running");

    let approval = Which::Pr
        .map(&conn, &reg, "orders#11", false)
        .unwrap()
        .unwrap();
    assert_eq!(approval["now"]["label"], "Waits for approval");
    assert_eq!(approval["now"]["words"], "5 asked since Dec 14 10:53");

    let ready = Which::Pr
        .map(&conn, &reg, "orders#12", false)
        .unwrap()
        .unwrap();
    assert_eq!(ready["now"]["label"], "Ready to merge");
    assert_eq!(ready["now"]["words"], "Auto-merge off");

    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn historical_waits_for_github_moves_render_with_readable_label() {
    let dir = std::env::temp_dir().join(format!("prw-card-map-legacy-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let conn = prw_store::store::open(&dir.join("pr-watch.db")).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    conn.write(|tx| {
        tx.exec(
            "INSERT INTO states (tbl, key, state, version, since, \"by\", why, owner_job, parked)
             VALUES ('pr', 'orders#20', 'waits_for_approval', 2, 2000, 'app', 'nothing_open', '', 0)",
            [],
        )?;
        tx.exec(
            "INSERT INTO moves (tbl, key, event, frm, \"to\", \"by\", at, why, version, refused)
             VALUES ('pr', 'orders#20', 'seen_reviewed', '', 'waits_for_github', 'check', 1000, 'seen', 1, 0),
                    ('pr', 'orders#20', 'nothing_open', 'waits_for_github', 'waits_for_approval', 'app', 2000, 'migrated', 2, 0)",
            [],
        )
    })
    .unwrap();
    let got = Which::Pr
        .map(&conn, &reg, "orders#20", false)
        .unwrap()
        .unwrap();
    assert_eq!(got["done"][0]["label"], "Waits for GitHub");
    assert_eq!(got["done"][0]["kind"], "github");
    assert_eq!(got["taken"][0], "pr:Waits for GitHub>Waits for approval");
    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}
