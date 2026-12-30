use std::collections::HashMap;
use std::sync::Mutex;

use prw_core::slack::{Channel, Fail, Kind, Message, Person, PkceInfo, Slack, Who};
use prw_core::tokens::TokenPlace;
use prw_store::store;
use prw_store::testhelp::TestDb;
use prw_types::fresh_dir;

use crate::kept::Kept;
use crate::reads::{Reads, FIRST_BACK};
use crate::watch::Watch;

fn who() -> Who {
    Who {
        user_id: "U0TEST01".into(),
        user: "alex".into(),
        team_id: "T0TEST01".into(),
        team: "Example Team".into(),
        url: "https://example.slack.com/".into(),
    }
}

fn chan(id: &str, name: &str, kind: Kind) -> Channel {
    Channel {
        id: id.into(),
        name: name.into(),
        kind,
        user: if kind == Kind::Direct {
            "U0TEST02".into()
        } else {
            String::new()
        },
    }
}

fn msg(channel: &str, ts: &str, user: &str, text: &str) -> Message {
    Message {
        channel: channel.into(),
        ts: ts.into(),
        thread: String::new(),
        user: user.into(),
        text: text.into(),
        replies: 0,
        link: String::new(),
    }
}

struct FakeSlack {
    who: Result<Who, Fail>,
    channels: Result<Vec<Channel>, Fail>,
    history: HashMap<String, Result<Vec<Message>, Fail>>,
    search: Result<Vec<Message>, Fail>,
    replies: Result<Vec<Message>, Fail>,
    history_calls: Mutex<Vec<(String, String)>>,
    search_calls: Mutex<Vec<(String, String)>>,
    replies_calls: Mutex<Vec<(String, String, String)>>,
    channels_calls: Mutex<usize>,
}

impl FakeSlack {
    fn ok(channels: Vec<Channel>) -> Self {
        Self {
            who: Ok(who()),
            channels: Ok(channels),
            history: HashMap::new(),
            search: Ok(Vec::new()),
            replies: Ok(Vec::new()),
            history_calls: Mutex::new(Vec::new()),
            search_calls: Mutex::new(Vec::new()),
            replies_calls: Mutex::new(Vec::new()),
            channels_calls: Mutex::new(0),
        }
    }

    fn with_history(mut self, channel: &str, res: Result<Vec<Message>, Fail>) -> Self {
        self.history.insert(channel.to_string(), res);
        self
    }

    fn with_search(mut self, res: Result<Vec<Message>, Fail>) -> Self {
        self.search = res;
        self
    }

    fn with_replies(mut self, res: Result<Vec<Message>, Fail>) -> Self {
        self.replies = res;
        self
    }
}

impl Slack for FakeSlack {
    fn check(&self, _token: &str) -> Result<Who, Fail> {
        self.who.clone()
    }

    fn who(&self) -> Result<Who, Fail> {
        self.who.clone()
    }

    fn channels(&self) -> Result<Vec<Channel>, Fail> {
        *self.channels_calls.lock().unwrap() += 1;
        self.channels.clone()
    }

    fn history(&self, channel: &str, oldest: &str) -> Result<Vec<Message>, Fail> {
        self.history_calls
            .lock()
            .unwrap()
            .push((channel.to_string(), oldest.to_string()));
        self.history
            .get(channel)
            .cloned()
            .unwrap_or_else(|| Ok(Vec::new()))
    }

    fn replies(&self, channel: &str, thread: &str, oldest: &str) -> Result<Vec<Message>, Fail> {
        self.replies_calls.lock().unwrap().push((
            channel.to_string(),
            thread.to_string(),
            oldest.to_string(),
        ));
        self.replies.clone()
    }

    fn search(&self, query: &str, oldest: &str) -> Result<Vec<Message>, Fail> {
        self.search_calls
            .lock()
            .unwrap()
            .push((query.to_string(), oldest.to_string()));
        self.search.clone()
    }

    fn person(&self, _user: &str) -> Result<Person, Fail> {
        Err(Fail::NoToken("none".into()))
    }

    fn token_place(&self) -> TokenPlace {
        TokenPlace::Store
    }

    fn save_token(&self, _token: &str) -> Result<TokenPlace, Fail> {
        Ok(TokenPlace::Store)
    }

    fn start_pkce(&self, _client_id: &str) -> Result<String, Fail> {
        Ok(String::new())
    }

    fn pkce_info(&self) -> PkceInfo {
        PkceInfo::default()
    }

    fn cancel_pkce(&self) {}
}

#[test]
fn first_and_second_rounds_advance_oldest_cursor() {
    let dir = fresh_dir("prw-slack-cursor");
    let conn = store::open(&dir.join("state.db")).unwrap();
    let now = 1_766_300_000;
    let first_oldest = format!("{}.000000", now - FIRST_BACK);

    let slack1 = FakeSlack::ok(vec![chan("C0TEST01", "build", Kind::Public)]).with_history(
        "C0TEST01",
        Ok(vec![
            msg("C0TEST01", "1766300000.000900", "U0TEST02", "hello"),
            msg("C0TEST01", "1766300000.001000", "U0TEST02", "world"),
        ]),
    );

    let watch = Watch::new(vec!["build".into()]);
    let r1 = Reads::run(&slack1, &conn, &watch, now);
    assert_eq!(r1.read, 1);
    assert_eq!(r1.kept, 2);
    assert_eq!(r1.stopped, None);
    assert_eq!(
        slack1.history_calls.lock().unwrap().as_slice(),
        [("C0TEST01".into(), first_oldest.clone())]
    );
    assert_eq!(
        slack1.search_calls.lock().unwrap().as_slice(),
        [("<@U0TEST01>".into(), first_oldest)]
    );
    let kept = Kept::on(&conn);
    assert_eq!(
        kept.cursor("C0TEST01").unwrap().unwrap().ts,
        "1766300000.001000"
    );

    let slack2 = FakeSlack::ok(vec![chan("C0TEST01", "build", Kind::Public)]).with_history(
        "C0TEST01",
        Ok(vec![msg("C0TEST01", "999999999.000001", "U0TEST02", "old")]),
    );
    let r2 = Reads::run(&slack2, &conn, &watch, now + 300);
    assert_eq!(r2.read, 1);
    assert_eq!(
        slack2.history_calls.lock().unwrap().as_slice(),
        [("C0TEST01".into(), "1766300000.001000".into())]
    );
    assert_eq!(
        kept.cursor("C0TEST01").unwrap().unwrap().ts,
        "1766300000.001000"
    );
}

#[test]
fn failed_message_insert_leaves_cursor_unchanged() {
    let dir = fresh_dir("prw-slack-atomic");
    let db_path = dir.join("state.db");
    let conn = store::open(&db_path).unwrap();
    TestDb::refuse_inserts(&db_path, "slack_messages", "disk full").unwrap();

    let slack = FakeSlack::ok(vec![chan("C0TEST01", "build", Kind::Public)]).with_history(
        "C0TEST01",
        Ok(vec![msg("C0TEST01", "1766300001.000000", "U0TEST02", "hi")]),
    );

    let round = Reads::run(
        &slack,
        &conn,
        &Watch::new(vec!["build".into()]),
        1_766_300_000,
    );
    assert!(matches!(round.stopped, Some(Fail::Failed { ref code, .. }) if code == "store"));
    assert_eq!(Kept::on(&conn).cursor("C0TEST01").unwrap(), None);
}

#[test]
fn unread_marks_others_and_mark_read_persists_across_search() {
    let dir = fresh_dir("prw-slack-unread");
    let conn = store::open(&dir.join("state.db")).unwrap();
    let now = 1_766_300_000;

    let slack1 = FakeSlack::ok(vec![chan("C0TEST01", "build", Kind::Public)]).with_history(
        "C0TEST01",
        Ok(vec![
            msg("C0TEST01", "1766300001.000000", "U0TEST01", "mine"),
            msg("C0TEST01", "1766300002.000000", "U0TEST02", "theirs"),
        ]),
    );

    Reads::run(&slack1, &conn, &Watch::new(vec!["build".into()]), now);
    let kept = Kept::on(&conn);
    assert_eq!(kept.unread_count().unwrap(), 1);
    assert_eq!(kept.unread().unwrap()[0].ts, "1766300002.000000");

    assert_eq!(kept.mark_read("C0TEST01", "1766300002.000000").unwrap(), 1);
    assert_eq!(kept.unread_count().unwrap(), 0);

    let slack2 =
        FakeSlack::ok(vec![chan("C0TEST01", "build", Kind::Public)]).with_search(Ok(vec![
            Message {
                channel: "C0TEST01".into(),
                ts: "1766300002.000000".into(),
                thread: String::new(),
                user: "U0TEST02".into(),
                text: "theirs <@U0TEST01>".into(),
                replies: 0,
                link: "https://example.slack.com/archives/C0TEST01/p1766300002000000".into(),
            },
        ]));

    Reads::run(&slack2, &conn, &Watch::new(vec!["build".into()]), now + 60);
    assert_eq!(kept.unread_count().unwrap(), 0);
    let mentions = kept.mentions().unwrap();
    assert_eq!(mentions.len(), 1);
    assert!(!mentions[0].unread);
    assert!(mentions[0].mention);
    assert_eq!(
        mentions[0].link,
        "https://example.slack.com/archives/C0TEST01/p1766300002000000"
    );
}

#[test]
fn rate_limit_halts_round_and_next_round_resumes_oldest_first() {
    let dir = fresh_dir("prw-slack-limit");
    let conn = store::open(&dir.join("state.db")).unwrap();
    let now = 1_766_300_000;
    let channels = vec![
        chan("C1", "one", Kind::Public),
        chan("C2", "two", Kind::Public),
        chan("C3", "three", Kind::Public),
    ];
    let watch = Watch::new(vec!["one".into(), "two".into(), "three".into()]);

    let slack1 = FakeSlack::ok(channels.clone())
        .with_history(
            "C1",
            Ok(vec![msg("C1", "1766300001.000000", "U0TEST02", "first")]),
        )
        .with_history(
            "C2",
            Err(Fail::Limited {
                wait: 30,
                line: "wait 30 s".into(),
            }),
        );

    let r1 = Reads::run(&slack1, &conn, &watch, now);
    assert_eq!(r1.read, 1);
    assert!(matches!(r1.stopped, Some(Fail::Limited { wait: 30, .. })));
    assert_eq!(slack1.history_calls.lock().unwrap().len(), 2);
    assert!(slack1.search_calls.lock().unwrap().is_empty());
    let kept = Kept::on(&conn);
    assert!(kept.cursor("C1").unwrap().is_some());
    assert!(kept.cursor("C2").unwrap().is_none());
    assert!(kept.cursor("C3").unwrap().is_none());

    let slack2 = FakeSlack::ok(channels);
    Reads::run(&slack2, &conn, &watch, now + 60);
    let order: Vec<String> = slack2
        .history_calls
        .lock()
        .unwrap()
        .iter()
        .map(|(ch, _)| ch.clone())
        .collect();
    assert_eq!(order, ["C2", "C3", "C1"]);
}

#[test]
fn watch_matches_id_and_hash_names_plus_all_dms() {
    let dir = fresh_dir("prw-slack-watch");
    let conn = store::open(&dir.join("state.db")).unwrap();

    let slack = FakeSlack::ok(vec![
        chan("C0TEST01", "alpha", Kind::Public),
        chan("C0TEST02", "build", Kind::Public),
        chan("C0TEST03", "other", Kind::Public),
        chan("D0TEST01", "", Kind::Direct),
        chan("G0TEST01", "mpdm-a-b", Kind::Group),
    ]);

    let watch = Watch::new(vec!["C0TEST01".into(), "#build".into()]);
    Reads::run(&slack, &conn, &watch, 1_766_300_000);
    let seen: Vec<String> = slack
        .history_calls
        .lock()
        .unwrap()
        .iter()
        .map(|(ch, _)| ch.clone())
        .collect();
    assert_eq!(seen, ["C0TEST01", "C0TEST02", "D0TEST01", "G0TEST01"]);
}

#[test]
fn non_fatal_channel_error_skips_and_continues() {
    let dir = fresh_dir("prw-slack-skip");
    let conn = store::open(&dir.join("state.db")).unwrap();

    let slack = FakeSlack::ok(vec![
        chan("C1", "one", Kind::Public),
        chan("C2", "two", Kind::Public),
    ])
    .with_history(
        "C1",
        Err(Fail::Failed {
            code: "not_in_channel".into(),
            line: "Slack returned not_in_channel".into(),
        }),
    )
    .with_history(
        "C2",
        Ok(vec![msg("C2", "1766300001.000000", "U0TEST02", "ok")]),
    );

    let watch = Watch::new(vec!["one".into(), "two".into()]);
    let round = Reads::run(&slack, &conn, &watch, 1_766_300_000);
    assert_eq!(round.stopped, None);
    assert_eq!(round.read, 1);
    assert_eq!(round.skipped.len(), 1);
    assert_eq!(round.skipped[0].channel, "C1");
}

#[test]
fn mentions_flagged_in_history_and_queried_in_search() {
    let dir = fresh_dir("prw-slack-mentions");
    let conn = store::open(&dir.join("state.db")).unwrap();
    let now = 1_766_300_000;

    let slack = FakeSlack::ok(vec![chan("C1", "build", Kind::Public)]).with_history(
        "C1",
        Ok(vec![msg(
            "C1",
            "1766300001.000000",
            "U0TEST02",
            "hey <@U0TEST01> look",
        )]),
    );

    Reads::run(&slack, &conn, &Watch::new(vec!["build".into()]), now);
    assert_eq!(slack.search_calls.lock().unwrap()[0].0, "<@U0TEST01>");
    let mentions = Kept::on(&conn).mentions().unwrap();
    assert_eq!(mentions.len(), 1);
    assert!(mentions[0].mention);
}

#[test]
fn no_token_stops_at_who_without_writes() {
    let dir = fresh_dir("prw-slack-notoken");
    let conn = store::open(&dir.join("state.db")).unwrap();

    let mut slack = FakeSlack::ok(Vec::new());
    slack.who = Err(Fail::NoToken("no token".into()));

    let round = Reads::run(&slack, &conn, &Watch::default(), 1_766_300_000);
    assert!(matches!(round.stopped, Some(Fail::NoToken(_))));
    assert_eq!(*slack.channels_calls.lock().unwrap(), 0);
    assert!(slack.history_calls.lock().unwrap().is_empty());
    assert!(slack.search_calls.lock().unwrap().is_empty());
    assert_eq!(Kept::on(&conn).unread_count().unwrap(), 0);
    assert_eq!(Kept::on(&conn).last_read_at().unwrap(), None);
}

#[test]
fn indexes_named_prs_and_ticket_keys_in_slack_links() {
    let dir = fresh_dir("prw-slack-links");
    let conn = store::open(&dir.join("state.db")).unwrap();
    let now = 1_766_300_000;

    let slack = FakeSlack::ok(vec![chan("C1", "build", Kind::Public)]).with_history(
        "C1",
        Ok(vec![Message {
            channel: "C1".into(),
            ts: "1766300010.000000".into(),
            thread: String::new(),
            user: "U0TEST02".into(),
            text: "please check <https://github.com/acme/shop/pull/42|PR 42> for PRJ-99".into(),
            replies: 1,
            link: "https://example.slack.com/archives/C1/p1766300010000000".into(),
        }]),
    );

    Reads::run(&slack, &conn, &Watch::new(vec!["build".into()]), now);
    assert_eq!(
        slack.replies_calls.lock().unwrap().as_slice(),
        [(
            "C1".into(),
            "1766300010.000000".into(),
            "1766300010.000000".into()
        )]
    );
    let kept = Kept::on(&conn);
    let by_pr = kept
        .linked_for_pr("github.com/acme/shop#42", &["PRJ-99".into()])
        .unwrap();
    assert_eq!(by_pr.len(), 1);
    assert_eq!(by_pr[0].channel_name, "build");
    assert_eq!(by_pr[0].replies, 1);

    let by_ticket = kept.linked_for_ticket("PRJ-99").unwrap();
    assert_eq!(by_ticket.len(), 1);
    assert_eq!(by_ticket[0].ts, "1766300010.000000");
}

#[test]
fn polls_zero_reply_threads_and_updates_parent_reply_count() {
    let dir = fresh_dir("prw-slack-zero-replies");
    let conn = store::open(&dir.join("state.db")).unwrap();
    let now = 1_766_300_100;
    let watch = Watch::new(vec!["build".into()]);

    let slack1 = FakeSlack::ok(vec![chan("C1", "build", Kind::Public)]).with_history(
        "C1",
        Ok(vec![Message {
            channel: "C1".into(),
            ts: "1766300010.000000".into(),
            thread: String::new(),
            user: "U0TEST02".into(),
            text: "check <https://github.com/acme/shop/pull/42|PR 42>".into(),
            replies: 0,
            link: String::new(),
        }]),
    );
    Reads::run(&slack1, &conn, &watch, now);

    let slack2 = FakeSlack::ok(vec![chan("C1", "build", Kind::Public)]).with_replies(Ok(vec![
        Message {
            channel: "C1".into(),
            ts: "1766300020.000000".into(),
            thread: "1766300010.000000".into(),
            user: "U0TEST03".into(),
            text: "first reply".into(),
            replies: 0,
            link: String::new(),
        },
        Message {
            channel: "C1".into(),
            ts: "1766300030.000000".into(),
            thread: "1766300010.000000".into(),
            user: "U0TEST04".into(),
            text: "second reply".into(),
            replies: 0,
            link: String::new(),
        },
    ]));
    let r2 = Reads::run(&slack2, &conn, &watch, now + 60);
    assert_eq!(r2.stopped, None);
    assert_eq!(
        slack2.replies_calls.lock().unwrap().as_slice(),
        [(
            "C1".into(),
            "1766300010.000000".into(),
            "1766300010.000000".into()
        )]
    );
    let linked = Kept::on(&conn)
        .linked_for_pr("github.com/acme/shop#42", &[])
        .unwrap();
    assert_eq!(linked.len(), 1);
    assert_eq!(linked[0].replies, 2);
    assert_eq!(
        linked[0].link,
        "https://example.slack.com/archives/C1/p1766300010000000"
    );
}

#[test]
fn thread_reply_store_error_stops_round() {
    let dir = fresh_dir("prw-slack-reply-store-err");
    let db_path = dir.join("state.db");
    let conn = store::open(&db_path).unwrap();
    let now = 1_766_300_100;
    let watch = Watch::new(vec!["build".into()]);

    let slack1 = FakeSlack::ok(vec![chan("C1", "build", Kind::Public)]).with_history(
        "C1",
        Ok(vec![Message {
            channel: "C1".into(),
            ts: "1766300010.000000".into(),
            thread: String::new(),
            user: "U0TEST02".into(),
            text: "hey <@U0TEST01>".into(),
            replies: 1,
            link: String::new(),
        }]),
    );
    Reads::run(&slack1, &conn, &watch, now);

    TestDb::refuse_inserts(&db_path, "slack_messages", "disk full").unwrap();
    let slack2 =
        FakeSlack::ok(vec![chan("C1", "build", Kind::Public)]).with_replies(Ok(vec![Message {
            channel: "C1".into(),
            ts: "1766300020.000000".into(),
            thread: "1766300010.000000".into(),
            user: "U0TEST03".into(),
            text: "follow up".into(),
            replies: 0,
            link: String::new(),
        }]));
    let r2 = Reads::run(&slack2, &conn, &watch, now + 60);
    assert!(matches!(
        r2.stopped,
        Some(Fail::Failed { ref code, .. }) if code == "store"
    ));
}

#[test]
fn message_at_uses_slack_ts_and_expires_old_threads() {
    let dir = fresh_dir("prw-slack-msg-at");
    let conn = store::open(&dir.join("state.db")).unwrap();
    let now = 1_766_900_000;
    let six_days_ago = now - 6 * 86_400;
    let ten_days_ago = now - 10 * 86_400;
    let watch = Watch::new(vec!["build".into()]);

    let slack1 = FakeSlack::ok(vec![chan("C1", "build", Kind::Public)]).with_history(
        "C1",
        Ok(vec![
            Message {
                channel: "C1".into(),
                ts: format!("{ten_days_ago}.000000"),
                thread: String::new(),
                user: "U0TEST02".into(),
                text: "old <@U0TEST01>".into(),
                replies: 1,
                link: String::new(),
            },
            Message {
                channel: "C1".into(),
                ts: format!("{six_days_ago}.000000"),
                thread: String::new(),
                user: "U0TEST02".into(),
                text: "recent <@U0TEST01>".into(),
                replies: 0,
                link: String::new(),
            },
        ]),
    );
    Reads::run(&slack1, &conn, &watch, now);

    let kept = Kept::on(&conn);
    let msgs = kept.messages_of("C1").unwrap();
    assert_eq!(msgs[0].at, ten_days_ago);
    assert_eq!(msgs[1].at, six_days_ago);

    let slack2 =
        FakeSlack::ok(vec![chan("C1", "build", Kind::Public)]).with_search(Ok(vec![Message {
            channel: "C1".into(),
            ts: format!("{six_days_ago}.000000"),
            thread: String::new(),
            user: "U0TEST02".into(),
            text: "recent <@U0TEST01>".into(),
            replies: 0,
            link: "https://example.slack.com/archives/C1/p1766381600000000".into(),
        }]));
    Reads::run(&slack2, &conn, &watch, now + 300);

    let msgs_after = kept.messages_of("C1").unwrap();
    assert_eq!(msgs_after[1].at, six_days_ago);
    let active = kept.active_threads(now - FIRST_BACK).unwrap();
    assert!(
        !active
            .iter()
            .any(|t| t.thread == format!("{ten_days_ago}.000000")),
        "10-day-old thread must expire"
    );
}
