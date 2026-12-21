use super::*;
use prw_types::fresh_dir;

#[test]
fn ended_fixes_reads_only_ended_fix_sessions_for_that_pr() {
    let dir = fresh_dir("prw-card-fixes");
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
    let dir = fresh_dir("prw-card-watched");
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
        let mut ctx = prw_pr::engine::Ctx::at(&mut conn, &reg, &state_dir, now);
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
    let dir = fresh_dir(&format!("prw-card-reads-{prs}"));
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
        let mut ctx = prw_pr::engine::Ctx::at(&mut conn, &reg, &state_dir, now);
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

struct Seeded {
    dir: std::path::PathBuf,
    state_dir: StateDir,
    conn: Db,
    reg: Registry,
}

impl Seeded {
    const NOW: &str = "2026-12-06T12:00:00Z";

    fn watching_orders(name: &str) -> Seeded {
        let dir = fresh_dir(name);
        let state_dir = StateDir::new(&dir);
        std::fs::write(
            state_dir.config(),
            json!({"repos": [{"repo": "acme/orders", "name": "orders"}]}).to_string(),
        )
        .unwrap();
        let conn = prw_store::store::open(&state_dir.db()).unwrap();
        let mut reg = Registry::default();
        prw_pr::register(&mut reg);
        Seeded {
            dir,
            state_dir,
            conn,
            reg,
        }
    }

    fn seen(&mut self, pic: Picture) {
        let now = clock::parse(Self::NOW).unwrap();
        let key = pic.key.clone();
        keep::Keep::on(&self.conn)
            .put_picture(PR, &key, now, &serde_json::to_string(&pic).unwrap())
            .unwrap();
        let mut ctx = prw_pr::engine::Ctx::at(&mut self.conn, &self.reg, &self.state_dir, now);
        prw_pr::request::PullRequest::first_seen(
            &mut ctx,
            &key,
            prw_pr::event::PrEvent::SeenDraft,
            Pr::Draft,
        )
        .unwrap();
    }

    fn seen_keys(&mut self, keys: &[String]) {
        for key in keys {
            self.seen(Picture {
                key: key.clone(),
                ..Picture::default()
            });
        }
    }

    fn statements_of_all_in(&self) -> (usize, Vec<String>) {
        prw_types::loads::Loads::reset();
        let cards = Card::all_in(&self.conn, &self.reg, &self.state_dir).unwrap();
        let statements = prw_types::loads::Loads::count(prw_types::loads::Load::Statements);
        (statements, cards.into_iter().map(|card| card.key).collect())
    }

    fn replied(&self, thread: &str, body: &str, answer: keep::SayEvent, at: i64) {
        let replies = keep::Replies::on(&self.conn);
        replies
            .put(&self.reg, "orders#1", thread, body, at)
            .unwrap();
        let id = replies.draft("orders#1", thread).unwrap().unwrap().id;
        for event in [keep::SayEvent::Due, keep::SayEvent::Claim, answer] {
            let say = keep::SayMove {
                event,
                who: prw_core::table::Who::App,
                why: "a test",
            };
            replies.move_to(&self.reg, id, &say, at).unwrap();
        }
    }
}

impl Drop for Seeded {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn orders_and_billing(name: &str, billing: usize) -> Seeded {
    let mut seeded = Seeded::watching_orders(name);
    let keys: Vec<String> = (1..=2)
        .map(|number| format!("orders#{number}"))
        .chain((1..=billing).map(|number| format!("billing#{number}")))
        .collect();
    seeded.seen_keys(&keys);
    seeded
}

#[test]
fn the_cards_of_a_page_read_run_no_statement_for_a_repo_no_longer_watched() {
    let (watched_only, cards) = orders_and_billing("prw-card-stmts-2", 0).statements_of_all_in();
    let (with_unwatched, cards_too) =
        orders_and_billing("prw-card-stmts-12", 10).statements_of_all_in();

    assert_eq!(cards, vec!["orders#1", "orders#2"]);
    assert_eq!(cards_too, cards);
    assert_eq!(
        with_unwatched, watched_only,
        "2 watched PRs: {watched_only}, with 10 unwatched: {with_unwatched}"
    );
}

#[test]
fn every_card_is_built_for_a_repo_no_longer_watched_too() {
    let seeded = orders_and_billing("prw-card-every", 10);

    let cards = Card::all(&seeded.conn, &seeded.reg).unwrap();

    assert_eq!(cards.len(), 12);
}

#[test]
fn each_answered_thread_shows_its_own_reply_its_post_time_and_whether_it_is_unsure() {
    let mut seeded = Seeded::watching_orders("prw-card-said");
    let thread = |id: &str| Thread {
        id: id.into(),
        ..Thread::default()
    };
    seeded.seen(Picture {
        key: "orders#1".into(),
        threads: vec![thread("t1"), thread("t2"), thread("t3")],
        ..Picture::default()
    });
    let keep = keep::Keep::on(&seeded.conn);
    keep.note_put("said", "orders#1/t1", "fixed: moved the retry")
        .unwrap();
    keep.note_put("said", "orders#1/t2", "your call: two ways")
        .unwrap();
    seeded.replied("t1", "Moved the retry.", keep::SayEvent::Done, 500);
    seeded.replied("t2", "Either works.", keep::SayEvent::Unsure, 600);
    seeded.replied("t3", "Not asked.", keep::SayEvent::Done, 700);

    let cards = Card::all(&seeded.conn, &seeded.reg).unwrap();

    let said = &cards[0].said;
    let shown = |id: &str| {
        (
            said[id]["reply"].clone(),
            said[id]["posted"].clone(),
            said[id]["unsure"].clone(),
        )
    };
    assert_eq!(
        shown("t1"),
        (
            json!("Moved the retry."),
            json!(clock::stamp(500)),
            json!(false)
        )
    );
    assert_eq!(
        shown("t2"),
        (json!("Either works."), Value::Null, json!(true))
    );
    assert!(said.get("t3").is_none());
}
