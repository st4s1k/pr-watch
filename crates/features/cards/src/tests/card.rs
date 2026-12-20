use super::*;

#[test]
fn ended_fixes_reads_only_ended_fix_sessions_for_that_pr() {
    let dir = std::env::temp_dir().join(format!("prw-card-fixes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let conn = prw_store::store::open(&dir.join("pr-watch.db")).unwrap();
    for (id, kind, pr, state, began, event_at) in [
        (
            "PRJ-191-accounts-191-fix",
            "fix",
            "accounts#191",
            "ended",
            100,
            150,
        ),
        ("live-fix", "fix", "accounts#191", "working", 200, 0),
        ("review-1", "review", "accounts#191", "ended", 300, 350),
        ("other-fix", "fix", "accounts#192", "ended", 400, 450),
    ] {
        conn.write(|tx| tx.exec(
            &format!(
                "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, began, event_at)
                 VALUES (?1, ?2, ?2, ?3, '', '', '', {began}, ?4, {began}, {event_at})"
            ),
            [id, kind, pr, state],
        ))
        .unwrap();
    }
    let fixes = Card::ended_fixes(&conn, "accounts#191").unwrap();
    assert_eq!(
        fixes,
        vec![EndedFix {
            id: "PRJ-191-accounts-191-fix".into(),
            ended_at: 150,
        }]
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_ticket_with_only_a_note_does_not_wait_for_a_decision() {
    let conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    let kept = json!([
        {"id": "q1", "for": "architect", "blocks": "", "note": true, "answer": null},
        {"id": "q2", "for": "lead", "blocks": "the build", "answer": null}
    ]);
    keep::Keep::on(&conn)
        .note_put(QUESTIONS, "PRJ-2", &kept.to_string())
        .unwrap();
    assert_eq!(
        Card::blocking_questions(&conn, Some(&"PRJ-2".parse().unwrap())),
        vec!["lead"]
    );
}

#[test]
fn a_decided_blocking_question_does_not_wait_for_a_decision() {
    let conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    let kept = json!([
        {"id": "q1", "for": "architect", "blocks": "the build", "answer": null, "decided": "Ticket closed in Jira"},
        {"id": "q2", "for": "lead", "blocks": "the build", "answer": null, "decided": null}
    ]);
    keep::Keep::on(&conn)
        .note_put(QUESTIONS, "PRJ-3", &kept.to_string())
        .unwrap();
    assert_eq!(
        Card::blocking_questions(&conn, Some(&"PRJ-3".parse().unwrap())),
        vec!["lead"]
    );
}

#[test]
fn all_in_drops_cards_of_unwatched_repos() {
    let dir = std::env::temp_dir().join(format!("prw-card-watched-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = prw_types::statedir::StateDir::new(&dir);
    std::fs::write(
        state_dir.config(),
        json!({"repos": [{"repo": "acme/orders", "name": "orders"}]}).to_string(),
    )
    .unwrap();

    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let mut reg = prw_store::registry::Registry::default();
    prw_pr::register(&mut reg);
    let now = prw_types::clock::parse("2026-12-06T12:00:00Z").unwrap();

    for key in ["orders#1", "billing#2"] {
        let pic = prw_pr::picture::Picture {
            key: key.into(),
            ..prw_pr::picture::Picture::default()
        };
        keep::Keep::on(&conn)
            .put_picture(PR, key, now, &serde_json::to_string(&pic).unwrap())
            .unwrap();
        let mut ctx = prw_pr::engine::Ctx {
            conn: &mut conn,
            state_dir: &state_dir,
            reg: &reg,
            now,
            settings: prw_core::config::Settings::of(&state_dir),
            auto_work: prw_store::check::AutoWork::default(),
            auto_branch: prw_store::check::AutoBranch::default(),
            pictures: prw_pr::pictureshelf::PictureShelf::new(),
        };
        prw_pr::request::PullRequest::first_seen(
            &mut ctx,
            key,
            prw_pr::event::PrEvent::SeenDraft,
            prw_pr::pr::Pr::Draft,
        )
        .unwrap();
    }

    let cards = Card::all_in(&conn, &reg, &state_dir).unwrap();
    let keys: Vec<&str> = cards.iter().map(|c| c.key.as_str()).collect();
    assert_eq!(keys, vec!["orders#1"]);

    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}

fn settings_reads_building_cards_for(prs: usize) -> u64 {
    let dir = std::env::temp_dir().join(format!("prw-card-reads-{prs}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = prw_types::statedir::StateDir::new(&dir);
    std::fs::write(
        state_dir.config(),
        json!({"repos": [{"repo": "acme/orders", "name": "orders"}]}).to_string(),
    )
    .unwrap();
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let mut reg = prw_store::registry::Registry::default();
    prw_pr::register(&mut reg);
    let now = prw_types::clock::parse("2026-12-06T12:00:00Z").unwrap();
    for number in 1..=prs {
        let key = format!("orders#{number}");
        let pic = prw_pr::picture::Picture {
            key: key.clone(),
            ..prw_pr::picture::Picture::default()
        };
        keep::Keep::on(&conn)
            .put_picture(PR, &key, now, &serde_json::to_string(&pic).unwrap())
            .unwrap();
        let mut ctx = prw_pr::engine::Ctx {
            conn: &mut conn,
            state_dir: &state_dir,
            reg: &reg,
            now,
            settings: prw_core::config::Settings::of(&state_dir),
            auto_work: prw_store::check::AutoWork::default(),
            auto_branch: prw_store::check::AutoBranch::default(),
            pictures: prw_pr::pictureshelf::PictureShelf::new(),
        };
        prw_pr::request::PullRequest::first_seen(
            &mut ctx,
            &key,
            prw_pr::event::PrEvent::SeenDraft,
            prw_pr::pr::Pr::Draft,
        )
        .unwrap();
    }
    let before = prw_core::configkept::ConfigKept::stats();
    let cards = Card::all_in(&conn, &reg, &state_dir).unwrap();
    let reads = prw_core::configkept::ConfigKept::stats() - before;
    assert_eq!(cards.len(), prs);
    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
    reads
}

#[test]
fn building_the_cards_reads_the_settings_file_the_same_times_whatever_the_number_of_prs() {
    let few = settings_reads_building_cards_for(3);
    let many = settings_reads_building_cards_for(30);
    assert_eq!(many, few);
}
