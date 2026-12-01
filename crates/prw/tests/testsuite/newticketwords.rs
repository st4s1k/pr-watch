use crate::common;
use crate::common::session_id;
use crate::newticket::{setup_new, started_chat, titled_draft};
use prw_core::session::Kind;

use common::chatworld::{chat, get, open_started, serve_at};
use common::ticketworld::{post, say, T0};
use common::World;
use serde_json::{json, Value};
use testkit::FakeJira;

fn created(jira: &FakeJira) -> Vec<Value> {
    jira.writes()
        .iter()
        .filter(|one| one.method == "POST" && one.path == "/rest/api/3/issue")
        .map(|one| serde_json::from_str(&one.body).expect("a JSON body"))
        .collect()
}

fn session_of(id: &str) -> &'static str {
    session_id(Kind::Chat, id, "", "")
}

fn draft_words(w: &World, session: &str, id: &str, word: &[&str]) -> testkit::Run {
    let words: Vec<&str> = ["ticket-draft", id]
        .into_iter()
        .chain(word.iter().copied())
        .collect();
    say(w, (session, "nt"), &words)
}

#[test]
fn a_draft_made_in_a_ticket_chat_a_clean_chat_and_a_pr_chat_reads_in_each() {
    let (w, _jira) = setup_new();
    let server = serve_at(&w, "nt", T0);

    for (args, session) in [
        (
            json!({"key": "PRJ-2121"}),
            session_id(Kind::Chat, "PRJ-2121", "", ""),
        ),
        (json!({}), ""),
        (
            json!({"pr": "orders#169"}),
            session_id(Kind::Chat, "", "orders", "169"),
        ),
    ] {
        let id = open_started(&server, "Chat", args.clone());
        let session = if session.is_empty() {
            session_of(&id)
        } else {
            session
        };
        assert!(
            common::wait(|| w.session(session).is_some()),
            "{args}: {session}"
        );
        titled_draft(&w, &id, session);

        let read = get(&server, &format!("/api/newticket/draft?chat={id}"));
        assert_eq!(read["summary"], "A task", "{args}: {read}");
        assert_eq!(read["ready"], true, "{args}: {read}");
    }
    server.stop();
}

#[test]
fn a_typed_create_it_creates_the_ticket_once_and_a_second_makes_no_second_ticket() {
    let (w, jira) = setup_new();
    let server = serve_at(&w, "nt", T0);
    let (id, session) = started_chat(&w, &server);
    titled_draft(&w, &id, session);

    let first = draft_words(&w, session, &id, &["create"]);
    let again = draft_words(&w, session, &id, &["create"]);

    assert_eq!(first.code, 0, "{}", first.err);
    assert!(first.out.starts_with("PRJ-2300 created. "), "{}", first.out);
    assert!(first.out.contains("/browse/PRJ-2300"), "{}", first.out);
    assert_eq!(created(&jira).len(), 1);
    assert_eq!(again.code, 0, "{}", again.err);
    assert_eq!(again.out, "PRJ-2300 created. Nothing was sent again.\n");
    assert_ne!(
        chat(&server, &id)["chat"]["state"],
        "ended",
        "the chat stays"
    );
    server.stop();
}

#[test]
fn the_word_and_the_press_make_the_same_call() {
    let (w, jira) = setup_new();
    let server = serve_at(&w, "nt", T0);
    let by_word = open_started(&server, "Chat", json!({"about": "one"}));
    let by_press = open_started(&server, "Chat", json!({"about": "two"}));
    for id in [&by_word, &by_press] {
        assert!(common::wait(|| w.session(session_of(id)).is_some()));
        titled_draft(&w, id, session_of(id));
    }

    let typed = draft_words(&w, session_of(&by_word), &by_word, &["create"]);
    let pressed = post(&server, "/api/newticket/create", &json!({"chat": by_press}));

    assert_eq!(typed.code, 0, "{}", typed.err);
    assert_eq!(pressed["ok"], true, "{pressed}");
    let bodies = created(&jira);
    assert_eq!(bodies.len(), 2);
    assert_eq!(bodies[0], bodies[1]);
    server.stop();
}

#[test]
fn a_typed_update_it_changes_the_ticket_once() {
    let (w, jira) = setup_new();
    let server = serve_at(&w, "nt", T0);
    let (id, session) = started_chat(&w, &server);
    assert_eq!(draft_words(&w, session, &id, &["edit", "PRJ-2121"]).code, 0);
    assert_eq!(
        draft_words(
            &w,
            session,
            &id,
            &["body", "# Add the void flag\n\nThe new words.\n"]
        )
        .code,
        0
    );

    let first = draft_words(&w, session, &id, &["update"]);
    let again = draft_words(&w, session, &id, &["update"]);

    assert_eq!(first.code, 0, "{}", first.err);
    assert!(first.out.starts_with("PRJ-2121 updated. "), "{}", first.out);
    let puts: Vec<_> = jira
        .writes()
        .into_iter()
        .filter(|one| one.method == "PUT")
        .collect();
    assert_eq!(puts.len(), 1);
    assert_eq!(puts[0].path, "/rest/api/3/issue/PRJ-2121");
    assert_eq!(again.out, "PRJ-2121 updated. Nothing was sent again.\n");
    server.stop();
}

#[test]
fn create_over_an_edit_draft_and_update_over_a_new_one_name_the_other_word() {
    let (w, jira) = setup_new();
    let server = serve_at(&w, "nt", T0);
    let (id, session) = started_chat(&w, &server);
    titled_draft(&w, &id, session);

    let update = draft_words(&w, session, &id, &["update"]);
    assert_eq!(draft_words(&w, session, &id, &["edit", "PRJ-2121"]).code, 0);
    let create = draft_words(&w, session, &id, &["create"]);

    assert_ne!(update.code, 0);
    assert!(
        update
            .err
            .contains("this draft makes a new ticket: run `create`"),
        "{}",
        update.err
    );
    assert_ne!(create.code, 0);
    assert!(
        create
            .err
            .contains("this draft changes PRJ-2121: run `update`"),
        "{}",
        create.err
    );
    assert!(jira.writes().is_empty(), "{:?}", jira.writes());
    server.stop();
}

#[test]
fn a_gone_drafts_read_says_what_was_written() {
    let (w, _jira) = setup_new();
    let server = serve_at(&w, "nt", T0);
    let (id, session) = started_chat(&w, &server);
    titled_draft(&w, &id, session);
    assert_eq!(draft_words(&w, session, &id, &["create"]).code, 0);

    let read = get(&server, &format!("/api/newticket/draft?chat={id}"));

    assert_eq!(read["ok"], false, "{read}");
    assert_eq!(read["written"]["message"], "PRJ-2300 created.", "{read}");
    assert!(
        read["written"]["link"]
            .as_str()
            .is_some_and(|link| link.ends_with("/browse/PRJ-2300")),
        "{read}"
    );
    server.stop();
}

fn left_pressing(w: &World, id: &str, pid: u32, at: i64) {
    let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
    let data: String = db
        .query_row("SELECT data FROM drafts WHERE chat = ?1", [id], |row| {
            row.get(0)
        })
        .unwrap();
    let mut draft: Value = serde_json::from_str(&data).unwrap();
    draft["pressing"] = json!({"pid": pid, "at": at});
    db.execute(
        "UPDATE drafts SET data = ?2 WHERE chat = ?1",
        [id, &draft.to_string()],
    )
    .unwrap();
}

fn gone_pid() -> u32 {
    let mut child = std::process::Command::new("true").spawn().unwrap();
    child.wait().unwrap();
    child.id()
}

#[test]
fn a_pressing_left_by_a_dead_word_does_not_block_the_next_press() {
    let (w, jira) = setup_new();
    let server = serve_at(&w, "nt", T0);
    let (id, session) = started_chat(&w, &server);
    titled_draft(&w, &id, session);

    left_pressing(&w, &id, std::process::id(), i64::MAX / 2);
    let held = draft_words(&w, session, &id, &["create"]);
    left_pressing(&w, &id, gone_pid(), i64::MAX / 2);
    let freed = draft_words(&w, session, &id, &["create"]);

    assert_ne!(held.code, 0);
    assert!(held.err.contains("It is being sent now."), "{}", held.err);
    assert_eq!(freed.code, 0, "{}", freed.err);
    assert!(freed.out.starts_with("PRJ-2300 created. "), "{}", freed.out);
    assert_eq!(created(&jira).len(), 1);
    server.stop();
}

#[test]
fn a_pressing_older_than_the_stuck_limit_does_not_block_the_next_press() {
    let (w, jira) = setup_new();
    let server = serve_at(&w, "nt", T0);
    let (id, session) = started_chat(&w, &server);
    titled_draft(&w, &id, session);

    let now = prw_core::clock::parse(T0).unwrap();
    let stuck = prw_core::clock::LOCK_STUCK;

    left_pressing(&w, &id, std::process::id(), now - stuck + 1);
    let held = post(&server, "/api/newticket/create", &json!({"chat": id}));
    left_pressing(&w, &id, std::process::id(), now - stuck);
    let freed = post(&server, "/api/newticket/create", &json!({"chat": id}));

    assert_eq!(held["message"], "It is being sent now.", "{held}");
    assert_eq!(freed["ok"], true, "{freed}");
    assert_eq!(created(&jira).len(), 1);
    server.stop();
}
