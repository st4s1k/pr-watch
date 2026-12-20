use prw_answers::repostool::{ReposAct, ReposAnswer, ReposPress, ReposPressOutcome};
use prw_window::accounts::Accounts;
use prw_window::fields::Fields;
use prw_window::prw::{Prw, Told};
use prw_window::settings::{Section, SettingsAsk, SettingsState};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Mutex;

const CHANGED: &str = "Settings changed outside this window. Showing the new values; try again.";

struct Counting {
    stamp: Mutex<String>,
    accounts: AtomicUsize,
    fields: AtomicUsize,
    repos: AtomicUsize,
    posts: Mutex<Vec<(String, Value)>>,
    reply: Mutex<Option<Told>>,
}

impl Counting {
    fn at(stamp: &str) -> Self {
        Counting {
            stamp: Mutex::new(stamp.to_string()),
            accounts: AtomicUsize::new(0),
            fields: AtomicUsize::new(0),
            repos: AtomicUsize::new(0),
            posts: Mutex::new(Vec::new()),
            reply: Mutex::new(None),
        }
    }

    fn stamp(&self) -> String {
        self.stamp.lock().unwrap().clone()
    }

    fn changed_to(&self, stamp: &str) {
        *self.stamp.lock().unwrap() = stamp.to_string();
    }

    fn counts(&self) -> (usize, usize, usize) {
        (
            self.accounts.load(Ordering::SeqCst),
            self.fields.load(Ordering::SeqCst),
            self.repos.load(Ordering::SeqCst),
        )
    }

    fn answered<T: Send + 'static>(value: T) -> Receiver<T> {
        let (send, receive) = mpsc::sync_channel(1);
        send.send(value).unwrap();
        receive
    }
}

impl Prw for Counting {
    fn accounts(&self) -> Receiver<Result<Accounts, String>> {
        self.accounts.fetch_add(1, Ordering::SeqCst);
        Self::answered(Ok(Accounts {
            stamp: self.stamp(),
            ..Default::default()
        }))
    }

    fn fields(&self) -> Receiver<Result<Fields, String>> {
        self.fields.fetch_add(1, Ordering::SeqCst);
        Self::answered(Ok(Fields {
            stamp: self.stamp(),
            ..Default::default()
        }))
    }

    fn repos_tool(&self) -> Receiver<Result<ReposAnswer, String>> {
        self.repos.fetch_add(1, Ordering::SeqCst);
        Self::answered(Ok(ReposAnswer {
            stamp: self.stamp(),
            ..Default::default()
        }))
    }

    fn repos_tool_press(&self, press: ReposPress) -> Receiver<Result<ReposPressOutcome, String>> {
        self.posts.lock().unwrap().push((
            "/api/settings/repos".to_string(),
            serde_json::to_value(&press).unwrap(),
        ));
        let told = self.reply.lock().unwrap().take().unwrap_or(Told {
            ok: true,
            body: json!({"ok": true, "message": "Saved.", "view": {"stamp": self.stamp()}}),
        });
        let mut outcome: ReposPressOutcome =
            serde_json::from_value(told.body.clone()).unwrap_or_default();
        outcome.ok = told.ok;
        if outcome.message.is_empty() {
            outcome.message = told.message();
        }
        Self::answered(Ok(outcome))
    }

    fn tool_read(&self, _path: String) -> Receiver<Told> {
        self.repos.fetch_add(1, Ordering::SeqCst);
        Self::answered(Told {
            ok: true,
            body: json!({"stamp": self.stamp()}),
        })
    }

    fn tool_post(&self, path: String, body: Value) -> Receiver<Told> {
        self.posts.lock().unwrap().push((path, body));
        let told = self.reply.lock().unwrap().take().unwrap_or(Told {
            ok: true,
            body: json!({"ok": true, "message": "Saved.", "view": {"stamp": self.stamp()}}),
        });
        Self::answered(told)
    }
}

fn settle(settings: &mut SettingsState, prw: &Counting) {
    for _ in 0..4 {
        settings.poll(prw, 0.0);
    }
}

fn loaded(prw: &Counting) -> SettingsState {
    let mut settings = SettingsState::new();
    settings.send(SettingsAsk::Read, prw);
    settings.send(SettingsAsk::Show(Section::ReposRules), prw);
    settle(&mut settings, prw);
    assert_eq!(prw.counts(), (1, 1, 1));
    settings
}

#[test]
fn opening_again_reads_the_three_feeds_again_and_keeps_the_old_answer_until_it_lands() {
    let prw = Counting::at("a");
    let mut settings = loaded(&prw);
    prw.changed_to("b");
    settings.opened(&prw, true);
    assert_eq!(prw.counts(), (2, 2, 2));
    assert_eq!(
        settings.accounts.as_ref().map(|shown| shown.stamp.as_str()),
        Some("a")
    );
    settle(&mut settings, &prw);
    assert_eq!(
        settings.accounts.as_ref().map(|shown| shown.stamp.as_str()),
        Some("b")
    );
}

#[test]
fn staying_open_or_opening_the_first_time_reads_nothing_more() {
    let prw = Counting::at("a");
    let mut settings = SettingsState::new();
    settings.opened(&prw, true);
    assert_eq!(prw.counts(), (0, 0, 0));
    let mut settings = loaded(&prw);
    settings.opened(&prw, true);
    settings.opened(&prw, true);
    assert_eq!(prw.counts(), (2, 2, 2));
    settings.opened(&prw, false);
    settings.opened(&prw, false);
    assert_eq!(prw.counts(), (2, 2, 2));
}

#[test]
fn another_stamp_from_the_my_prs_read_reads_the_three_feeds_and_the_same_stamp_reads_none() {
    let prw = Counting::at("a");
    let mut settings = loaded(&prw);
    settings.file_changed("a", &prw);
    assert_eq!(prw.counts(), (1, 1, 1));
    settings
        .tools
        .repos
        .drafts
        .insert("add repo".into(), "acme/orders".into());
    prw.changed_to("b");
    settings.file_changed("b", &prw);
    settle(&mut settings, &prw);
    assert_eq!(prw.counts(), (2, 2, 2));
    assert_eq!(
        settings
            .tools
            .repos
            .drafts
            .get("add repo")
            .map(String::as_str),
        Some("acme/orders")
    );
    settings.file_changed("b", &prw);
    assert_eq!(prw.counts(), (2, 2, 2));
}

#[test]
fn a_press_answer_stamp_makes_the_next_my_prs_stamp_no_news_for_the_repos_feed() {
    let prw = Counting::at("a");
    let mut settings = loaded(&prw);
    prw.changed_to("c");
    settings
        .tools
        .repos
        .send("rule 0", ReposAct::RuleDrop { n: 0 }, &prw);
    settle(&mut settings, &prw);
    settings.file_changed("c", &prw);
    assert_eq!(prw.repos.load(Ordering::SeqCst), 1);
}

#[test]
fn a_press_carries_the_stamp_of_the_answer_on_screen() {
    let prw = Counting::at("a");
    let mut settings = loaded(&prw);
    settings
        .tools
        .repos
        .send("rule 0", ReposAct::RuleDrop { n: 0 }, &prw);
    let posts = prw.posts.lock().unwrap().clone();
    assert_eq!(
        posts,
        [(
            "/api/settings/repos".to_string(),
            json!({"do": "rule.drop", "n": 0, "stamp": "a"})
        )]
    );
}

#[test]
fn a_refused_press_shows_its_line_and_takes_the_new_view() {
    let prw = Counting::at("a");
    let mut settings = loaded(&prw);
    *prw.reply.lock().unwrap() = Some(Told {
        ok: false,
        body: json!({"ok": false, "message": CHANGED, "errors": {}, "view": {"stamp": "b"}}),
    });
    settings
        .tools
        .repos
        .send("rule 0", ReposAct::RuleDrop { n: 0 }, &prw);
    settle(&mut settings, &prw);
    let said = settings.tools.repos.presses.said("rule 0").expect("a line");
    assert_eq!((said.ok, said.words.as_str()), (false, CHANGED));
    assert_eq!(
        settings
            .tools
            .repos
            .feed
            .answer
            .as_ref()
            .map(|shown| shown.stamp.as_str()),
        Some("b")
    );
}
